using UnrealBuildTool;
public class DesertRailTarget : TargetRules {
    public DesertRailTarget(TargetInfo Target) : base(Target) {
        Type = TargetType.Game;
        DefaultBuildSettings = BuildSettingsVersion.V2;
        ExtraModuleNames.Add("DesertRail");
    }
}