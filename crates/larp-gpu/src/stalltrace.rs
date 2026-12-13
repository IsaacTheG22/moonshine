//! `LARP_STALL_TRACE=<ms>`: say where every thread is when the title stops
//! presenting for longer than `<ms>` (1 or `on` means 50), so a log can
//! pinpoint stalls the frame line's timers do not account for (a frame of
//! 150 ms whose timers add up to 30).
//!
//! A watcher thread polls the time of the last present every 5 ms. When a gap
//! passes the threshold it takes two looks 25 ms apart at every thread of
//! the process and writes one line per thread that ran or moved between the
//! looks (and for the threads we know are waiting, none): the thread's id and
//! name, the processor time it used between the looks, and where it is
//! (`module+offset`, or the allocation base for memory no module owns, which
//! is where title code runs). A thread that used no time and did not move is
//! blocked; its place says in what.
//!
//! A look suspends a thread for a few microseconds (suspend, read the
//! registers, resume, no allocation in between, so a thread holding the
//! heap's lock cannot block the watcher). Off, a present costs one atomic
//! store.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, GetThreadContext};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, GetThreadTimes, OpenThread, ResumeThread, SuspendThread,
    THREAD_GET_CONTEXT, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
};

/// The threshold in microseconds (0: off), read from the environment once.
fn threshold_us() -> u64 {
    static T: OnceLock<u64> = OnceLock::new();
    *T.get_or_init(|| {
        let v = std::env::var("LARP_STALL_TRACE").unwrap_or_default();
        match v.trim().to_ascii_lowercase().as_str() {
            "" | "0" | "off" => 0,
            "on" | "1" => 50_000,
            n => n.parse::<u64>().map_or(0, |ms| ms.saturating_mul(1000)),
        }
    })
}

/// Microseconds since [`epoch`] of the last present.
static LAST_PRESENT_US: AtomicU64 = AtomicU64::new(0);

fn epoch() -> Instant {
    static E: OnceLock<Instant> = OnceLock::new();
    *E.get_or_init(Instant::now)
}

fn now_us() -> u64 {
    epoch().elapsed().as_micros() as u64
}

/// One of the title's frames reached the host's present.
pub(crate) fn present() {
    if threshold_us() == 0 {
        return;
    }
    LAST_PRESENT_US.store(now_us().max(1), Relaxed);
    static WATCHER: std::sync::Once = std::sync::Once::new();
    WATCHER.call_once(|| {
        tracing::info!("stall trace: on, looking at every thread when no frame is presented for {} ms", threshold_us() / 1000);
        let _ = std::thread::Builder::new().name("stall-trace".into()).spawn(watch);
    });
}

#[derive(Clone, Copy, Default)]
struct Look {
    tid: u32,
    /// User plus kernel time used so far, in 100 ns.
    cpu: u64,
    rip: u64,
    ok: bool,
}

fn filetime(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

fn thread_ids() -> Vec<u32> {
    let mut out = Vec::new();
    // SAFETY: a snapshot of this process's threads, walked with a sized entry.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let pid = GetCurrentProcessId();
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            if e.th32OwnerProcessID == pid {
                out.push(e.th32ThreadID);
            }
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// Looks at every thread but the caller's. Between the suspend and the
/// resume of a thread only system calls run, with no allocation.
fn look(tids: &[u32], into: &mut Vec<Look>) {
    into.clear();
    // SAFETY: plain thread queries; `CONTEXT` is aligned by its type and
    // filled only for the control registers.
    unsafe {
        let me = GetCurrentThreadId();
        for &tid in tids {
            if tid == me {
                continue;
            }
            let h: HANDLE = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
            if h.is_null() {
                continue;
            }
            let mut l = Look { tid, ..Default::default() };
            let (mut c, mut x, mut k, mut u): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
            if GetThreadTimes(h, &mut c, &mut x, &mut k, &mut u) != 0 {
                l.cpu = filetime(k) + filetime(u);
            }
            if SuspendThread(h) != u32::MAX {
                let mut ctx: CONTEXT = std::mem::zeroed();
                ctx.ContextFlags = CONTEXT_CONTROL_AMD64;
                if GetThreadContext(h, &mut ctx) != 0 {
                    l.rip = ctx.Rip;
                    l.ok = true;
                }
                ResumeThread(h);
            }
            CloseHandle(h);
            into.push(l);
        }
    }
}

/// `module+offset` for an address, or `region 0xbase+offset` for memory no
/// module owns (title code, which the loader maps itself).
fn place(rip: u64) -> String {
    // SAFETY: queries about an address; the buffers are sized.
    unsafe {
        let mut m = std::mem::zeroed();
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            rip as *const u16,
            &mut m,
        ) != 0
        {
            let mut name = [0u16; 260];
            let n = GetModuleFileNameW(m, name.as_mut_ptr(), name.len() as u32) as usize;
            let path = String::from_utf16_lossy(&name[..n.min(name.len())]);
            let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
            return format!("{file}+{:#x}", rip - m as u64);
        }
        let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        if VirtualQuery(rip as *const _, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
            return format!("region {:#x}+{:#x}", mbi.AllocationBase as u64, rip - mbi.AllocationBase as u64);
        }
        format!("{rip:#x}")
    }
}

fn name_of(tid: u32) -> String {
    use windows_sys::Win32::System::Threading::GetThreadDescription;
    // SAFETY: the returned string is the system's, freed with LocalFree.
    unsafe {
        let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
        if h.is_null() {
            return String::new();
        }
        let mut p: *mut u16 = std::ptr::null_mut();
        let mut s = String::new();
        if GetThreadDescription(h, &mut p) >= 0 && !p.is_null() {
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            windows_sys::Win32::Foundation::LocalFree(p.cast());
        }
        CloseHandle(h);
        s
    }
}

fn watch() {
    let limit = threshold_us();
    let mut reported_for = 0u64;
    let (mut a, mut b) = (Vec::with_capacity(512), Vec::with_capacity(512));
    loop {
        std::thread::sleep(Duration::from_millis(5));
        let last = LAST_PRESENT_US.load(Relaxed);
        if last == 0 || last == reported_for || now_us().saturating_sub(last) < limit {
            continue;
        }
        reported_for = last;
        let tids = thread_ids();
        a.reserve(tids.len());
        b.reserve(tids.len());
        look(&tids, &mut a);
        std::thread::sleep(Duration::from_millis(25));
        look(&tids, &mut b);
        let gap_ms = now_us().saturating_sub(last) as f64 / 1000.0;
        let advanced = LAST_PRESENT_US.load(Relaxed) != last;
        tracing::warn!(
            "stall trace: no present for {gap_ms:.0} ms (a look 25 ms apart follows{}): {} threads",
            if advanced { "; the frame has since been presented" } else { "" },
            b.len()
        );
        for y in b.iter().filter(|y| y.ok) {
            let x = a.iter().find(|x| x.tid == y.tid);
            let used_ms = x.map_or(0.0, |x| y.cpu.saturating_sub(x.cpu) as f64 / 1e4);
            let moved = x.is_none_or(|x| x.rip != y.rip);
            tracing::warn!(
                "  stall trace: thread {} \"{}\": cpu {used_ms:.1} ms of 25, {} at {}",
                y.tid,
                name_of(y.tid),
                if moved { "moving" } else { "stayed" },
                place(y.rip)
            );
        }
    }
}
