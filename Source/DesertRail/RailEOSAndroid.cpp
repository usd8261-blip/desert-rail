#include "CoreMinimal.h"

#if PLATFORM_ANDROID
#include "eos_sdk.h"
#include <sys/stat.h>

extern FString GInternalFilePath;
extern "C" EOS_HPlatform EOS_CALL __real_EOS_Platform_Create(const EOS_Platform_Options* Options);

// UE 4.27 constructs a relative cache path on Android. EOS 1.20 needs an
// absolute native path, outside Unreal's virtual file system.
extern "C" EOS_HPlatform EOS_CALL __wrap_EOS_Platform_Create(const EOS_Platform_Options* Options)
{
    if (!Options || !Options->CacheDirectory || Options->CacheDirectory[0] == '/')
    {
        return __real_EOS_Platform_Create(Options);
    }

    EOS_Platform_Options LocalOptions = *Options;
    const FString CacheDir = GInternalFilePath / TEXT("RailEOS");
    FTCHARToUTF8 Path(*CacheDir);
    struct stat Info = {};
    const bool bReady = GInternalFilePath.StartsWith(TEXT("/")) &&
        (mkdir(Path.Get(), 0700) == 0 || (stat(Path.Get(), &Info) == 0 && S_ISDIR(Info.st_mode)));
    LocalOptions.CacheDirectory = bReady ? Path.Get() : nullptr;
    UE_LOG(LogTemp, Display, TEXT("RAIL_ANDROID_EOS private_cache=%d"), bReady ? 1 : 0);
    return __real_EOS_Platform_Create(&LocalOptions);
}
#endif
