using UnrealBuildTool;

public class DesertRail : ModuleRules {
    public DesertRail(ReadOnlyTargetRules Target) : base(Target) {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PublicDependencyModuleNames.AddRange(new[] {"Core","CoreUObject","Engine","InputCore","Slate","SlateCore","RHI","RenderCore","Sockets","Networking"});
    }
}
