using UnrealBuildTool;
using System.IO;
public class DesertRail : ModuleRules {
    public DesertRail(ReadOnlyTargetRules Target) : base(Target) {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PublicDependencyModuleNames.AddRange(new[] {"Core","CoreUObject","Engine","InputCore","Slate","SlateCore","RHI","RenderCore"});
        string CoreDir = Path.GetFullPath(Path.Combine(ModuleDirectory, "../../RailCore/target/release"));
        PublicAdditionalLibraries.Add(Path.Combine(CoreDir,"railcore.dll.lib"));
        RuntimeDependencies.Add("$(BinaryOutputDir)/railcore.dll",Path.Combine(CoreDir,"railcore.dll"));
    }
}
