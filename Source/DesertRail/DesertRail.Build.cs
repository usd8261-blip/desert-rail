using UnrealBuildTool;

public class DesertRail : ModuleRules {
    public DesertRail(ReadOnlyTargetRules Target) : base(Target) {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PrivateDependencyModuleNames.AddRange(new[] {"OnlineSubsystem","OnlineSubsystemUtils"});
        if (Target.Type == TargetType.Game && (Target.Platform == UnrealTargetPlatform.Android || Target.Platform == UnrealTargetPlatform.Win64)) {
            PrivateDependencyModuleNames.AddRange(new[] {"EOSShared","EOSSDK","OnlineSubsystemEOS","VoiceChat","EOSVoiceChat"});
            PrivateIncludePaths.Add(System.IO.Path.Combine(EngineDirectory,"Plugins/Online/OnlineSubsystemEOS/Source/OnlineSubsystemEOS/Private"));
            PrivateDefinitions.Add("RAIL_DEVICE=1");
        }
        PublicDependencyModuleNames.AddRange(new[] {"Core","CoreUObject","Engine","InputCore","Slate","SlateCore","ApplicationCore","RHI","RenderCore","Sockets","Networking"});
    }
}
