using UnrealBuildTool;
public class DesertRailTarget : TargetRules {
    public DesertRailTarget(TargetInfo Target) : base(Target) {
        Type = TargetType.Game;
        DefaultBuildSettings = BuildSettingsVersion.V2;
        if (Target.Platform == UnrealTargetPlatform.Android) {
            // Only the final Android game link changes. Keep the prebuilt UE4 libraries intact.
            bOverrideBuildEnvironment = true;
            AdditionalLinkerArguments += " -Wl,--wrap=EOS_Platform_Create";
        }
        ExtraModuleNames.Add("DesertRail");
    }
}
