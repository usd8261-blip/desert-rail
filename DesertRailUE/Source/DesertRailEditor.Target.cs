using UnrealBuildTool;
public class DesertRailEditorTarget : TargetRules {
    public DesertRailEditorTarget(TargetInfo Target) : base(Target) {
        Type = TargetType.Editor;
        DefaultBuildSettings = BuildSettingsVersion.V2;
        ExtraModuleNames.AddRange(new[] {"DesertRail", "RailTools"});
    }
}