#include "RailBakeCommandlet.h"
#include "Modules/ModuleManager.h"
#include "AssetRegistryModule.h"
#include "Engine/Texture2D.h"
#include "Materials/Material.h"
#include "Materials/MaterialExpressionCustom.h"
#include "Materials/MaterialExpressionSceneTexture.h"
#include "Materials/MaterialExpressionTextureCoordinate.h"
#include "Materials/MaterialExpressionTextureObject.h"
#include "Materials/MaterialExpressionTextureObjectParameter.h"
#include "Materials/MaterialExpressionVectorParameter.h"
#include "Materials/MaterialExpressionVertexColor.h"
#include "Materials/MaterialExpressionComponentMask.h"
#include "Misc/FileHelper.h"
#include "Misc/PackageName.h"
#include "UObject/Package.h"

IMPLEMENT_MODULE(FDefaultModuleImpl, RailTools);

URailBakeCommandlet::URailBakeCommandlet()
{
    IsClient=false;
    IsEditor=true;
    IsServer=false;
    LogToConsole=true;
}

namespace
{
template<class T>
T* Asset(const FString& Name)
{
    FString Path=TEXT("/Game/Rail/")+Name;
    auto* Package=CreatePackage(*Path);
    Package->FullyLoad();
    auto* Object=FindObject<T>(Package,*Name);
    if(!Object)
    {
        Object=NewObject<T>(Package,*Name,RF_Public|RF_Standalone);
        FAssetRegistryModule::AssetCreated(Object);
    }
    Object->PreEditChange(nullptr);
    return Object;
}

bool Write(UObject* Object)
{
    UPackage* Package=Object->GetOutermost();
    Object->PostEditChange();
    Package->MarkPackageDirty();
    FString FileName=FPackageName::LongPackageNameToFilename(Package->GetName(),FPackageName::GetAssetPackageExtension());
    return UPackage::SavePackage(Package,Object,RF_Public|RF_Standalone,*FileName,GError,nullptr,false,true,SAVE_NoError);
}

struct FGraph
{
    UMaterial* M;
    TMap<FString,UMaterialExpression*> Sources;
    int32 Row=0;
    bool Valid=true;
    FGraph(const FString& Name)
    {
        M=Asset<UMaterial>(Name);
        M->Expressions.Empty();
        M->BaseColor=FColorMaterialInput();
        M->Roughness=FScalarMaterialInput();
        M->Metallic=FScalarMaterialInput();
        M->EmissiveColor=FColorMaterialInput();
        M->Opacity=FScalarMaterialInput();
        M->Normal=FVectorMaterialInput();
    }
    template<class T>
    T* Node(int32 X,int32 Y)
    {
        auto* Expr=NewObject<T>(M);
        Expr->MaterialExpressionEditorX=X;
        Expr->MaterialExpressionEditorY=Y;
        Expr->MaterialExpressionGuid=FGuid::NewGuid();
        M->Expressions.Add(Expr);
        return Expr;
    }
    UMaterialExpression* Source(const FString& Name)
    {
        if(auto** Found=Sources.Find(Name)) return *Found;
        UMaterialExpression* Expr=nullptr;
        int32 Y=Row++*170;
        if(Name==TEXT("Pigment")) Expr=Node<UMaterialExpressionVertexColor>(-1500,Y);
        else if(Name==TEXT("Tags")) Expr=Node<UMaterialExpressionTextureCoordinate>(-1500,Y);
        else if(Name==TEXT("SceneRGB"))
        {
            auto* Class=FindObjectChecked<UClass>(nullptr,TEXT("/Script/Engine.MaterialExpressionSceneTexture"));
            auto* Src=static_cast<UMaterialExpressionSceneTexture*>(NewObject<UMaterialExpression>(M,Class));
            Src->MaterialExpressionEditorX=-1500; Src->MaterialExpressionEditorY=Y;
            M->Expressions.Add(Src);
            Src->SceneTextureId=PPI_PostProcessInput0;
            Expr=Src;
        }
        else
        {
            auto* Param=Node<UMaterialExpressionVectorParameter>(-1500,Y);
            Param->ParameterName=FName(*Name);
            Param->ExpressionGUID=FGuid::NewGuid();
            Param->DefaultValue=FLinearColor(0,0,0,0);
            Expr=Param;
        }
        Sources.Add(Name,Expr);
        return Expr;
    }
    UMaterialExpressionCustom* Program(const FString& Name,const FString& Arguments,int32 Y,bool RGBOnly=false)
    {
        auto* C=Node<UMaterialExpressionCustom>(-820,Y);
        C->Description=Name;
        C->OutputType=RGBOnly?CMOT_Float3:CMOT_Float4;
        C->Inputs.Empty();
        TArray<FString> Args;
        Arguments.ParseIntoArrayWS(Args);
        for(const FString& Arg:Args)
        {
            FCustomInput In;
            In.InputName=FName(*Arg);
            In.Input.Connect(0,Source(Arg));
            C->Inputs.Add(In);
        }
        FString Root=FPaths::ProjectDir()/TEXT("MaterialSource");
        FString Common,Body;
        if(!FFileHelper::LoadFileToString(Common,*(Root/TEXT("Noise.hlsl"))) ||
           !FFileHelper::LoadFileToString(Body,*(Root/(Name+TEXT(".hlsl")))))
        {
            UE_LOG(LogTemp,Error,TEXT("Missing material source %s"),*Name);
            Valid=false;
        }
        C->Code=Common+TEXT("\n")+Body;
        return C;
    }
    UMaterialExpression* Mask(UMaterialExpression* Src,bool A)
    {
        auto* Split=Node<UMaterialExpressionComponentMask>(-300,A?190:0);
        Split->Input.Connect(0,Src);
        Split->R=Split->G=Split->B=!A;
        Split->A=A;
        return Split;
    }
    bool Finish(){return Valid && Write(M);}
};
}

int32 URailBakeCommandlet::Main(const FString& Params)
{
    TArray<uint8> Photo;
    if(!FFileHelper::LoadFileToArray(Photo,*(FPaths::ProjectDir()/TEXT("MaterialSource/family.rgba"))) ||
        Photo.Num()!=384*256*4) return 1;
    for(int32 I=0;I<Photo.Num();I+=4) Swap(Photo[I],Photo[I+2]);
    auto* Family=Asset<UTexture2D>(TEXT("Family"));
    Family->Source.Init(384,256,1,1,TSF_BGRA8,Photo.GetData());
    Family->SRGB=true;
    Family->MipGenSettings=TMGS_NoMipmaps;
    Family->AddressX=TA_Clamp;
    Family->AddressY=TA_Clamp;
    if(!Write(Family)) return 2;
    // Tileable relief fields in RGB: oxidised plate, timber, canvas.
    const int32 Size=2048;
    TArray<FColor> Atlas;
    Atlas.SetNumUninitialized(Size*Size);
    FRandomStream Grain(7519);
    auto Tone=[](float X){return uint8(FMath::Clamp(X,0.f,255.f));};
    for(int32 Y=0;Y<Size;Y++){
        float V=Y*(2*PI/Size),Scratch=Grain.FRand();
        for(int32 X=0;X<Size;X++){
            float U=X*(2*PI/Size),Dust=Grain.FRand()-.5f;
            float Swell=FMath::Sin(3*U+FMath::Sin(13*V))+FMath::Sin(5*V-2*U);
            float GrainLine=V*80+Swell*1.35f+FMath::Sin(9*U+V*32);
            float Ring=FMath::Abs(FMath::Sin(GrainLine));
            float Wood=154-88*FMath::Pow(Ring,9.f)+Dust*38+Swell*10+12*FMath::Cos(GrainLine*4);
            float Rust=FMath::PerlinNoise2D({FMath::Sin(U)*44+FMath::Cos(V)*29,FMath::Sin(V)*36-FMath::Cos(U)*48});
            float Steel=126+Rust*72+Dust*58+(Scratch>.964f?48*FMath::Sin(6*U):0)-(Dust>.479f?64:0);
            float Weave=127+Dust*31+41*FMath::Cos(256*U+.4f*Swell)*FMath::Cos(256*V)+29*FMath::Sin(512*V);
            // Periodic soil in alpha. Integer lattice periods keep all octaves seamless.
            float Soil=128+Dust*34;
            for(int32 Octave=0;Octave<7;++Octave){
                int32 Period=8<<Octave;
                float A=float(X)*Period/Size,B=float(Y)*Period/Size;
                int32 I=int32(A),J=int32(B);
                auto Sample=[Period](int32 L,int32 M){
                    uint32 H=uint32((L%Period)+(M%Period)*Period+Period*Period);
                    H=(H^(H>>16))*0x7feb352du;
                    H=(H^(H>>15))*0x846ca68bu;
                    return float((H^(H>>16))&65535u)/32768.f-1.f;
                };
                float S=FMath::SmoothStep(0.f,1.f,A-I),T=FMath::SmoothStep(0.f,1.f,B-J);
                float Field=FMath::Lerp(FMath::Lerp(Sample(I,J),Sample(I+1,J),S),
                    FMath::Lerp(Sample(I,J+1),Sample(I+1,J+1),S),T);
                Soil+=Field*(52.f-5.f*Octave);
                if(Octave==2) Wood+=Field*25;
                if(Octave==3) Steel+=Field*34;
                if(Octave==4) Weave+=Field*18;
            }
            Atlas[Y*Size+X]=FColor(Tone(Steel),Tone(Wood),Tone(Weave),Tone(Soil));
        }
    }
    auto* GrainMap=Asset<UTexture2D>(TEXT("RailDetail"));
    GrainMap->Source.Init(Size,Size,1,1,TSF_BGRA8,(uint8*)Atlas.GetData());
    GrainMap->SRGB=false;
    GrainMap->CompressionSettings=TC_Masks;
    GrainMap->AddressX=GrainMap->AddressY=TA_Wrap;
    if(!Write(GrainMap))return 2;
    {
        FGraph G(TEXT("Surface"));
        G.M->bUseFullPrecision=true;
        auto* Print=G.Node<UMaterialExpressionTextureObject>(-1500,-230);
        Print->Texture=Family;
        G.Sources.Add(TEXT("Portrait"),Print);
        auto* Detail=G.Node<UMaterialExpressionTextureObject>(-1500,-340);
        Detail->Texture=GrainMap;
        Detail->SamplerType=SAMPLERTYPE_Masks;
        G.Sources.Add(TEXT("Relief"),Detail);
        auto* P=G.Program(TEXT("Surface"),TEXT("Pigment Tags Portrait Relief Geo Track Climate Features Timers Lamps"),0);
        G.M->BaseColor.Connect(0,G.Mask(P,false));
        G.M->Roughness.Connect(0,G.Mask(P,true));
        auto* Mirror=G.Node<UMaterialExpressionTextureObjectParameter>(-1500,-470);
        Mirror->ParameterName=TEXT("WetView");
        Mirror->Texture=Family;
        Mirror->ExpressionGUID=FGuid::NewGuid();
        G.Sources.Add(TEXT("WetView"),Mirror);
        G.M->EmissiveColor.Connect(0,G.Program(TEXT("Glow"),TEXT("Pigment Tags Timers Lamps Bore LocalFX Features Climate WetView ReflectEye ReflectFront ReflectRight ReflectUp"),650,true));
        G.M->bTangentSpaceNormal=false;
        G.M->Normal.Connect(0,G.Program(TEXT("Finish"),TEXT("Tags Features Timers Climate"),1020,true));
        auto* Metal=G.Program(TEXT("Alloy"),TEXT("Tags Features Lamps"),1350,true);
        G.M->Metallic.Connect(0,Metal);
        if(!G.Finish()) return 3;
    }
    {
        FGraph G(TEXT("Water"));
        G.M->bTangentSpaceNormal=false;
        auto* Reflection=G.Node<UMaterialExpressionTextureObjectParameter>(-1500,-470);
        Reflection->ParameterName=TEXT("FloodView");
        Reflection->Texture=Family;
        Reflection->ExpressionGUID=FGuid::NewGuid();
        G.Sources.Add(TEXT("FloodView"),Reflection);
        auto* P=G.Program(TEXT("Water"),TEXT("Timers Lake Geo Features Climate Pigment"),0);
        G.M->BaseColor.Connect(0,G.Mask(P,false));
        G.M->Roughness.Connect(0,G.Mask(P,true));
        G.M->Normal.Connect(0,G.Program(TEXT("Ripples"),TEXT("Timers Climate Features Pigment"),650,true));
        G.M->EmissiveColor.Connect(0,G.Program(TEXT("FloodReflection"),TEXT("Timers Climate Features Pigment FloodView ReflectEye ReflectFront ReflectRight ReflectUp Flood"),1020,true));
        if(!G.Finish()) return 4;
    }
    for(FString Name:{TEXT("Glass"),TEXT("Vapour")})
    {
        FGraph G(Name);
        G.M->SetShadingModel(MSM_Unlit);
        G.M->BlendMode=BLEND_Translucent;
        G.M->TwoSided=true;
        auto* P=G.Program(Name,TEXT("Tags Pigment Timers Climate Options Track"),0);
        G.M->EmissiveColor.Connect(0,G.Mask(P,false));
        G.M->Opacity.Connect(0,G.Mask(P,true));
        if(!G.Finish()) return 5;
    }
    {
        FGraph G(TEXT("Horizon"));
        G.M->SetShadingModel(MSM_Unlit);
        G.M->TwoSided=true;
        G.M->bIsSky=true;
        G.M->EmissiveColor.Connect(0,G.Program(TEXT("Horizon"),TEXT("Timers Climate SunRay Lamps LocalFX Features"),0,true));
        if(!G.Finish()) return 6;
    }
    {
        FGraph G(TEXT("Atmosphere"));
        G.M->MaterialDomain=MD_PostProcess;
        G.M->BlendableLocation=BL_AfterTonemapping;
        G.M->SetShadingModel(MSM_Unlit);
        G.M->EmissiveColor.Connect(0,G.Program(TEXT("Atmosphere"),TEXT("SceneRGB Timers Climate Options LocalFX Grade Grading"),0,true));
        if(!G.Finish()) return 7;
    }
    UE_LOG(LogTemp,Display,TEXT("RAIL_ASSETS_OK"));
    return 0;
}
