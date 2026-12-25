# Helper programs

Small programs of other developers (memory cleaners, disk analyzers, screenshot tools...) can be started from the
right-click menu of the toolbar and of the dock. AVE UI doesn't download, install or update them: it only starts the
ones that the user picks.

## For users

Settings > Helper programs:

- **Free unused memory** is part of AVE UI, it needs nothing else. It is also on the menu of the bars, and on a click on
  the module "Memory usage" of the toolbar.
- **Add a program** accepts any `exe`, `lnk`, `bat` or `cmd`. The arguments are optional, they go to the program as they
  are written.
- The known programs that are already installed can be added to the menu with their arguments filled in.

## For contributors

The programs are saved in `Settings::helper_programs` (`libs/core/src/state/settings/helpers.rs`).

To add a known program, extend `KNOWN_PROGRAMS` in `src/ui/react/settings/modules/helpers/domain.ts`:

- `files`: names of its executables, used to find it on the start menu.
- `actions`: one for each thing that it can do from the command line. Take the arguments from its official
  documentation, not from other sites.
- The texts are on `helpers.known` and `helpers.actions`, in `en.yml` and `tr.yml`.

Leave out the programs that install kernel drivers to read sensors or to control the fans: Windows and the anti-cheats
of some games block them.

`SeelenCommand.Run` isn't allowed on the actions of the toolbar plugins on purpose, a plugin from the internet could
start anything with it. `SeelenCommand.FreeSystemMemory` is allowed.
