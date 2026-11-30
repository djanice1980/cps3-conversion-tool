Widescreen CPS3 game for MiSTer (Jotego's jtcps3 core), made by tools/cps3table.py from your own set or pack

Copy the folders to the MiSTer SD card root (/media/fat):
    _Arcade/_CPS3 Widescreen/*.mra   -> /media/fat/_Arcade/_CPS3 Widescreen/
    games/mame/*.zip                  -> /media/fat/games/mame/
The core itself (jtcps3) must already be installed in /media/fat/_Arcade/cores/, and while Jotego's CPS3 core is
in beta it also needs jtbeta.zip in games/mame, the same as his own CPS3 MRAs. The MRA uses only its own zip, so
your normal CPS3 zips stay untouched.

The program is the official one with the widescreen patch and nothing else: the region is read from the BIOS, so
the core's "BIOS region" setting works as for the unpatched game. (From a Darksoft pack, his changes for his BIOS
are taken out first.) Turn widescreen on in the game's service menu: SCREEN MODE, then save.

The MRA follows Jotego's published CPS3 MRAs (same header, ROM order and interleave); the tool checked that it
assembles to the program it was made from. It has not been run on a MiSTer.
