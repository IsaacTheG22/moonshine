# Launcher first run: what a new user does today

The Play tab shows four steps (`launcher/src/pages/first-run.ts`):
1. **Choose your game folder** (was: pick the folder by hand in a file dialog).
2. **Moonshine core** (found automatically when the launcher sits next to `moonshine.exe`; otherwise "Locate core").
3. **Import saves** (optional; "Skip" or "Import later from Saves").
4. **Prepare shaders** (Full / Balanced / Fast), which can take minutes, then Finish.

PC Setup (pagefile, GPU preference, shader cache profile, runtimes) is a separate tab; failures there are not part of the steps.

## Cut so far
- **Find automatically** (this change): step 1 has a button that looks in `<drive>:\XboxGames\*\Content`, `Games\*` and the drive root for
  `game_scarlett_master.exe` and takes the first hit (`first_run::game_folders_under`, unit tested). Nothing is written until the folder validates.
- The "Prepare report" button (Console) zips the logs for a bug report.

## Next cuts (proposals, not done)
1. Run "Find automatically" once when the first run starts and only show the picker if it finds nothing; show every hit when there are several.
2. Merge steps 3 and 4: after saves import, start Prepare shaders without another click; show an ETA from the last prepared run (`launcher.log` has the counts).
3. Fold the three PC Setup checks that matter (pagefile, GPU preference, runtimes) into the same list as warnings with a one-click fix.
4. Ship the runtimes (`dlss`, `streamline`, `xess`, ...) in the zip so "Get runtimes" is not a step; keep it as repair.
