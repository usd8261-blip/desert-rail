using UnrealBuildTool;

public class RailTools : ModuleRules {
    public RailTools(ReadOnlyTargetRules Target) : base(Target) {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PrivateDependencyModuleNames.AddRange(new[] {"Core","CoreUObject","Engine","UnrealEd","AssetRegistry","RenderCore"});
    }
}
