#ifndef ENDFIELD_DIRECT_H
#define ENDFIELD_DIRECT_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define ENDFIELD_DIRECT_OK                    0
#define ENDFIELD_DIRECT_ERR_NULL_POINTER     -1
#define ENDFIELD_DIRECT_ERR_INVALID_UTF8     -2
#define ENDFIELD_DIRECT_ERR_STARTER_NOT_FOUND -3
#define ENDFIELD_DIRECT_ERR_GAME_NOT_FOUND   -4
#define ENDFIELD_DIRECT_ERR_PANIC            -5

/**
 * Start Endfield without showing the launcher. Games.exe is created suspended
 * and used as the parent process. This call waits until the game exits, then
 * ends the suspended starter. When `out_exit_code` is not NULL, the game's
 * exit code is written there.
 *
 * @param starter_path  UTF-8 path to Games.exe, Launcher.exe, or the launcher folder.
 * @param game_path     UTF-8 path to Endfield.exe or the game folder.
 * @param args          Optional UTF-8 arguments for Endfield.exe. May be NULL.
 * @param out_exit_code Optional pointer for the game exit code. May be NULL.
 * @return 0 on success, a negative ENDFIELD_DIRECT_ERR_* value when input is
 *         invalid or a file is missing, or a positive Win32 GetLastError()
 *         code (740 means ERROR_ELEVATION_REQUIRED).
 */
int32_t endfield_direct_launch(
    const char *starter_path,
    const char *game_path,
    const char *args,
    uint32_t *out_exit_code
);

#ifdef __cplusplus
}
#endif

#endif /* ENDFIELD_DIRECT_H */
