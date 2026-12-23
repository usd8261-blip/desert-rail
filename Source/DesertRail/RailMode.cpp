#include "RailMode.h"
#include "RailMesh.h"
#include "RailOnline.h"
#include "RailSession.h"
#include "Framework/Application/SlateApplication.h"
#include "Camera/CameraComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Components/PointLightComponent.h"
#include "Components/SpotLightComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/Canvas.h"
#include "Engine/Texture2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Kismet/KismetSystemLibrary.h"
#include "UnrealClient.h"

namespace
{
template<class T> T* Add(AActor* Owner)
{
    auto* C=NewObject<T>(Owner);
    C->SetMobility(EComponentMobility::Movable);
    C->SetupAttachment(Owner->GetRootComponent());
    C->RegisterComponent();
    return C;
}
int32 VirtualCode(FKey K)
{
    if(K==EKeys::Period||K==EKeys::Decimal)return 190;
    if(K==EKeys::LeftMouseButton) return 1;
    if(K==EKeys::RightMouseButton) return 2;
    if(K==EKeys::MiddleMouseButton) return 4;
    if(K==EKeys::ThumbMouseButton) return 5;
    if(K==EKeys::ThumbMouseButton2) return 6;
    if(K==EKeys::LeftShift||K==EKeys::RightShift) return 16;
    if(K==EKeys::LeftControl||K==EKeys::RightControl) return 17;
    const uint32 *VK=nullptr,*Ch=nullptr;
    FInputKeyManager::Get().GetCodesFromKey(K,VK,Ch);
    if(VK && *VK>0 && *VK<256) return *VK;
    return Ch && *Ch<128 ? FChar::ToUpper(TCHAR(*Ch)):0;
}
}
ARailMode::ARailMode()
{
    GameStateClass=ARailWorld::StaticClass();
    DefaultPawnClass=ARailEngine::StaticClass();
    PlayerControllerClass=ARailController::StaticClass();
    HUDClass=ARailHUD::StaticClass();
}
bool ARailController::InputKey(FKey Key,EInputEvent Event,float Value,bool Pad)
{
    int32 K=VirtualCode(Key);
    if(!K || Pad || (Key==EKeys::F4 && IsInputKeyDown(EKeys::LeftAlt)))
        return Super::InputKey(Key,Event,Value,Pad);
    if(Event==IE_Released) State.Held[K]=0;
    if(Event==IE_Pressed || Event==IE_DoubleClick)
    {
        if(!State.Held[K] && Events<64) State.Press[Events++]=K;
        State.Held[K]=1;
    }
    return true;
}
bool ARailController::InputAxis(FKey Key,float Delta,float Dt,int32 Count,bool Pad)
{
    if(!bShowMouseCursor && Key==EKeys::MouseX) State.DX+=Delta;
    else if(!bShowMouseCursor && Key==EKeys::MouseY) State.DY-=Delta;
    else return Super::InputAxis(Key,Delta,Dt,Count,Pad);
    return true;
}
void ARailController::FlushPressedKeys()
{
    Super::FlushPressedKeys();
    State=FRailInput{};
    Events=0;
}
void ARailController::Cursor(bool Visible)
{
    if(Ready && bShowMouseCursor==Visible) return;
    Ready=true;
    bShowMouseCursor=Visible;
    if(Visible)
        SetInputMode(FInputModeGameAndUI().SetHideCursorDuringCapture(false).SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock));
    else SetInputMode(FInputModeGameOnly().SetConsumeCaptureMouseDown(false));
}
void ARailHUD::DrawHUD()
{
    Super::DrawHUD();
    if(!Canvas || !Session) return;
    float W=Canvas->SizeX,H=Canvas->SizeY;
    if(ShowMirrors && Mirrors.Num()==2)
    {
        float Scale=FMath::Min(FMath::Max(1.f,FMath::Min(W/1280,H/760)),FMath::Min(W/820,H/530));
        for(int I=0;I<2;I++)
        {
            float X=W*.5f+(I==0?-W*.2f-6*Scale:6*Scale);
            DrawTexture(Mirrors[I],X,12*Scale,W*.2f,72*Scale,1,0,-1,1,FLinearColor::White,BLEND_Opaque);
        }
    }
    Session->Draw(*this,W,H);
}
ARailEngine::ARailEngine()
{
    bReplicates=true;
    bAlwaysRelevant=true;
    SetReplicateMovement(false);
    PrimaryActorTick.bCanEverTick=true;
    RootComponent=CreateDefaultSubobject<USceneComponent>(TEXT("RailRoot"));
    View=CreateDefaultSubobject<UCameraComponent>(TEXT("Camera"));
    View->SetupAttachment(RootComponent);
}
void ARailEngine::BeginPlay()
{
    Super::BeginPlay();
    if(IsLocallyControlled())InitializeLocal();
}
void ARailEngine::InitializeLocal()
{
    SetActorLocationAndRotation(FVector(0,0,12000),FRotator::ZeroRotator);
#if UE_BUILD_SHIPPING
    CheckRun=false;
#else
    CheckRun=FParse::Param(FCommandLine::Get(),TEXT("RailTest"));
#endif
    Core=new FRailSession(this,CheckRun);
    for(FString Name:{TEXT("Surface"),TEXT("Water"),TEXT("Glass"),TEXT("Vapour"),TEXT("Horizon"),TEXT("Atmosphere")})
    {
        FString Path=FString::Printf(TEXT("/Game/Rail/%s.%s"),*Name,*Name);
        auto* Asset=LoadObject<UMaterialInterface>(nullptr,*Path);
        if(!Asset){UE_LOG(LogTemp,Error,TEXT("Rail material missing: %s"),*Name);return;}
        Materials.Add(UMaterialInstanceDynamic::Create(Asset,this));
    }
    Mesh=NewObject<URailMesh>(this);
    Mesh->SetupAttachment(RootComponent);
    Mesh->SetMobility(EComponentMobility::Movable);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Mesh->SetCastShadow(true);
    for(int I=0;I<4;I++) Mesh->SetMaterial(I,Materials[I]);
    Mesh->RegisterComponent();
    Terrain=NewObject<URailMesh>(this);
    Terrain->SetupAttachment(RootComponent);
    Terrain->SetMobility(EComponentMobility::Movable);
    Terrain->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    // Only the ground samples this target. Exclude it from its own reflected view.
    Materials.Add(UMaterialInstanceDynamic::Create(Materials[0]->Parent,this));
    Terrain->SetMaterial(0,Materials.Last());
    Terrain->SetCastShadow(true);
    Terrain->RegisterComponent();
    Sky=Add<UStaticMeshComponent>(this);
    Sky->SetCastShadow(false);
    Sky->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Sky->SetStaticMesh(LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Sphere.Sphere")));
    Sky->SetRelativeScale3D(FVector(4000));
    Sky->SetMaterial(0,Materials[4]);
    View->AddOrUpdateBlendable(Materials[5],1.f);
    Sun=Add<UDirectionalLightComponent>(this);
    Sun->SetDynamicShadowDistanceMovableLight(7800);
    Fill=Add<USkyLightComponent>(this);
    Dust=Add<UExponentialHeightFogComponent>(this);
    Dust->SetFogHeightFalloff(.045f);
    for(int I=0;I<2;I++)
    {
        auto* Light=Add<USpotLightComponent>(this);
        Light->SetLightColor(FLinearColor(1,.82,.59));
        Light->SetInnerConeAngle(10);
        Light->SetOuterConeAngle(22);
        Light->SetAttenuationRadius(I?3400:6100);
        Light->SetCastShadows(false);
        Beams.Add(Light);
        auto* Camera=Add<USceneCaptureComponent2D>(this);
        Camera->bCaptureEveryFrame=false;
        Camera->bCaptureOnMovement=false;
        Camera->CaptureSource=SCS_FinalColorLDR;
        Camera->FOVAngle=74;
        Camera->MaxViewDistanceOverride=16500;
        Rear.Add(Camera);
    }
    WetCamera=Add<USceneCaptureComponent2D>(this);
    WetCamera->bCaptureEveryFrame=false;
    WetCamera->bCaptureOnMovement=false;
    WetCamera->CaptureSource=SCS_SceneColorHDR;
    WetCamera->MaxViewDistanceOverride=14500;
    WetCamera->HideComponent(Terrain);
    WetCamera->ShowFlags.SetDynamicShadows(false);
    WetCamera->ShowFlags.SetVolumetricFog(false);
    for(int I=0;I<12;I++)
    {
        auto* Light=Add<UPointLightComponent>(this);
        Light->SetCastShadows(false);
        Light->SetLightColor(FLinearColor(1,.66,.35));
        Lamps.Add(Light);
    }
    UE_LOG(LogTemp,Display,TEXT("RAIL_UE_READY"));
}
void ARailEngine::EndPlay(const EEndPlayReason::Type Reason)
{
    if(auto* PC=Cast<APlayerController>(Controller)) if(auto* Hud=Cast<ARailHUD>(PC->GetHUD())) Hud->Session=nullptr;
    delete Core;
    Core=nullptr;
    Super::EndPlay(Reason);
}
void ARailEngine::Present(const FRailFrame& F,ARailHUD* Hud)
{
    using V=FVector;
    const V Eye(F.Eye.X,F.Eye.Y,F.Eye.Z);
    const FRotator Look(F.Look.X,F.Look.Y,0);
    View->SetRelativeLocationAndRotation(Eye,Look);
    View->SetFieldOfView(F.Eye.W);
    Sky->SetRelativeLocation(Eye);
    Mesh->Upload(F);
    const bool Studio=F.Has(17);
    Sky->SetVisibility(!Studio);
    Core->UploadGround(Terrain,Studio);
    if(CheckRun&&Frames==86)Core->TestGround();
    const float Night=Studio?0:F.Weather.X,Rain=F.Weather.Y,Snow=F.Weather.Z,Storm=F.Weather.W;
    const float Mist=F.Clock.Z,Flash=F.Clock.W;
    const bool Tunnel=F.Tunnel.W>.5f;
    const float Angle=(F.Clock.Y-5)*PI/96;
    FRotator Direction(-18-38*FMath::Max(0.f,FMath::Sin(Angle)),28+F.Clock.Y*1.35f,0);
    Sun->SetRelativeRotation(Direction);
    Sun->SetIntensity(Studio?3.5f:(6.2f*(1-Night)+.24f*Night)*(1-.68f*Rain-.38f*Storm)+Flash*8);
    Sun->SetLightColor(FMath::Lerp(FLinearColor(1,.84,.66),FLinearColor(.29,.48,.95),Night));
    Sun->SetCastShadows(F.Has(1));
    Fill->SetIntensity((Studio?.9f:(.76f-.67f*Night))*(Tunnel?.06f:1));
    if(Frames==5) Fill->RecaptureSky();
    Dust->SetStartDistance(Tunnel?800:200);
    Dust->SetFogDensity(Studio?0:Tunnel?.008f:.026f+Mist*.145f+Storm*.31f+Rain*.076f);
    auto Haze=FMath::Lerp(FLinearColor(.88,.63,.39),FLinearColor(.57,.68,.8),FMath::Max(Rain,Snow));
    Dust->SetFogInscatteringColor(FMath::Lerp(Haze,FLinearColor(.018,.029,.06),Night));
    auto Param=[&](FName Name,float A,float B,float C){
        for(auto* M:Materials) M->SetVectorParameterValue(Name,FLinearColor(A,B,C,1));
    };
    auto Ray=-Direction.Vector();
    Param(TEXT("SunRay"),Ray.X,Ray.Y,Ray.Z);
    Param(TEXT("Track"),F.Train.X,F.Train.Y,F.Train.Z);
    Param(TEXT("Timers"),F.Clock.X,Night,F.Clock.Y);
    Param(TEXT("Climate"),Rain,Snow,Storm);
    Param(TEXT("Geo"),F.World.X,F.World.Y,F.World.W);
    Param(TEXT("Lamps"),F.Has(11),F.Train.W,F.Has(13));
    Param(TEXT("Bore"),F.Tunnel.X,F.Tunnel.Y,F.Tunnel.Z);
    Param(TEXT("Lake"),F.Lake.X,F.Lake.Y,F.Lake.Z);
    Param(TEXT("Features"),F.Has(2),F.World.Z,F.Has(4));
    Param(TEXT("Options"),F.Has(4),F.Has(8),F.Has(7));
    Param(TEXT("LocalFX"),Flash,Mist,F.Has(16)||Tunnel||Studio);
    Param(TEXT("Grade"),F.Has(9),F.Has(10),F.Story.Y);
    Param(TEXT("Grading"),F.Grading.X,F.Grading.Y,F.Grading.Z);
    // The village sits 48 cm above the terrain used by the rain puddles.
    const bool Flood=F.Has(19) && !PLATFORM_ANDROID;
    // Do not sample a raised mirror for rain puddles at track level.
    if(Flood)Materials.Last()->SetVectorParameterValue(TEXT("Features"),FLinearColor(F.Has(2),0,F.Has(4),1));
    const float WaterZ=Flood?48.f:0.f;
    const bool Capture=!Studio&&F.Has(4)&&(Flood||F.World.Z>.01f)&&Eye.Z>WaterZ&&Eye.Z<3200&&!Tunnel;
    Param(TEXT("Flood"),Capture&&Flood,0,0);
    if(Capture){
        if(!WetCamera->TextureTarget){
            auto* Tex=NewObject<UTextureRenderTarget2D>(this);
            Tex->InitCustomFormat(768,432,PF_FloatRGBA,true);
            WetCamera->TextureTarget=Tex;
            Materials.Last()->SetTextureParameterValue(TEXT("WetView"),Tex);
            Materials[1]->SetTextureParameterValue(TEXT("FloodView"),Tex);
        }
        V Ref(Eye.X,Eye.Y,2*WaterZ-Eye.Z);
        FRotator Rot(-Look.Pitch,Look.Yaw,0);
        const float Tan=FMath::Tan(FMath::DegreesToRadians(F.Eye.W*.5f));
        const auto& Input=CastChecked<ARailController>(Controller)->State;
        const float Aspect=float(Input.W)/FMath::Max(1,int(Input.H));
        const float Span=Tan*1.065f*FMath::Max(1.f,(16.f/9)/Aspect);
        WetCamera->FOVAngle=FMath::RadiansToDegrees(2*FMath::Atan(Span));
        WetCamera->SetRelativeLocationAndRotation(Ref,Rot);
        auto Axis=[&](FName Name,V A){
            const FLinearColor Value(A.X,A.Y,A.Z);
            Materials.Last()->SetVectorParameterValue(Name,Value);
            Materials[1]->SetVectorParameterValue(Name,Value);
        };
        Axis(TEXT("ReflectEye"),Ref*.01f+V(0,0,120));
        Axis(TEXT("ReflectFront"),Rot.Vector());
        Axis(TEXT("ReflectRight"),Rot.RotateVector(V::RightVector)/Span);
        Axis(TEXT("ReflectUp"),Rot.RotateVector(V::UpVector)*(16.f/9/Span));
        WetCamera->CaptureSceneDeferred();
    }
    auto& Post=View->PostProcessSettings;
    Post.bOverride_ScreenSpaceReflectionIntensity=true;
    Post.ScreenSpaceReflectionIntensity=F.Has(4)?100.f:0.f;
    float Yaw=FMath::RadiansToDegrees(F.Train.Z);
    const V Train(F.Train.Y*100,F.Train.X*100,0);
    const FRotator R(0,Yaw,0);
    Beams[0]->SetRelativeLocationAndRotation(Train+R.RotateVector(V(558,0,425)),FRotator(-5,Yaw,0));
    Beams[0]->SetIntensity(Studio?0:F.Light.Z>0?400000:Tunnel?22000:60000*Night);
    Beams[1]->SetRelativeLocationAndRotation(Eye+Look.Vector()*12,Look);
    Beams[1]->SetIntensity(F.Has(12)?85000:0);
    auto Lamp=[&](int I,V Pos,float Radius,float Power){
        Lamps[I]->SetRelativeLocation(Pos);
        Lamps[I]->SetAttenuationRadius(Radius);
        Lamps[I]->SetIntensity(Studio?0:Power);
    };
    Lamp(0,Train+R.RotateVector(V(-400,0,407)),480,F.Has(11)?680:0);
    Lamp(1,Eye,810,(F.Has(14)?0:160*Night)+F.Light.W*1800);
    Lamp(2,V(F.Light.Y*100,F.Light.X*100,340),3500,18000*F.Light.Z);
    Lamp(3,V(F.Station.Y*100,F.Station.X*100,335),1300,F.Station.Z*2300);
    for(int I=0;I<3;I++)
    {
        auto House=F.Houses[I];
        bool Lit=FMath::Sin(F.Clock.X*13+I)+FMath::Sin(F.Clock.X*4.8f)>-1.6f;
        Lamp(I+4,V(House.Y*100,House.X*100,231),540,House.Z*(Lit?540:48));
    }
    Lamp(7,Eye+V(0,0,150),1200,F.Has(18)&&Eye.Z<0?1200:0);
    for(int I=0;I<4;++I){
        const auto& Bulb=F.Bulbs[I];
        Lamp(8+I,V(Bulb.X,Bulb.Y,Bulb.Z),365,F.Has(11)?Bulb.W:0.f);
    }
    Dust->SetVolumetricFog(F.Has(5)&&!Studio);
    Hud->ShowMirrors=F.Has(3);
    if(Hud->ShowMirrors)
    {
        for(int I=0;I<2;I++)
        {
            if(!Rear[I]->TextureTarget)
            {
                auto* Tex=NewObject<UTextureRenderTarget2D>(this);
                Tex->InitCustomFormat(320,96,PF_B8G8R8A8,false);
                Rear[I]->TextureTarget=Tex;
                Hud->Mirrors.Add(Tex);
            }
            float Sign=I?1.f:-1.f;
            Rear[I]->SetRelativeLocationAndRotation(Train+R.RotateVector(V(-280,285*Sign,398)),FRotator(-9,Yaw+180+Sign*6.8f,0));
            if(Frames%2==I) Rear[I]->CaptureSceneDeferred();
        }
    }
}

void ARailEngine::Check(FRailInput& I)
{
    I.Focus=1; I.Dt=1.f/30;I.X=I.Y=-1;
    auto* P=CastChecked<ARailController>(Controller);
    auto Tap=[P](FKey K){
        P->InputKey(K,IE_Pressed,1,false);
        P->InputKey(K,IE_Released,0,false);
    };
    if(Core->TouchUI&&FParse::Param(FCommandLine::Get(),TEXT("RailTouchTest"))){
        auto& S=*Core;
        if(Frames==2){S.Menu(2);S.Run.Clock=32;S.Run.Train=80;S.Run.Weather=4;}
        if(Frames==36){S.Aboard=false;S.Player={76,4,0};S.Yaw=-90;S.Pitch=0;S.Speed=0;}
        FRailLayout L(I.W,I.H,S.Page);
        FVector2D Points[10];for(auto& Q:Points)Q={-1,-1};
        if(Frames>=4&&Frames<30)Points[0]=FVector2D(184,L.H-174-FMath::Min(75,4*(Frames-4)))*L.Scale;
        if(Frames>=63&&Frames<96){
            Points[1]=FVector2D(184+FMath::Min(48,4*(Frames-63)),L.H-174-FMath::Min(44,4*(Frames-63)))*L.Scale;
            Points[2]=FVector2D(L.W-165+.8f*(Frames-63),L.H-181)*L.Scale;
        }
        S.TouchFrame(I,P->Events,Points);
        if(Frames==27||Frames==52||Frames==86||Frames==110)
            UE_LOG(LogTemp,Display,TEXT("TOUCH_TEST %dx%d frame=%d stick=%.2f,%.2f dx=%.2f ammo=%d"),I.W,I.H,Frames,I.StickX,I.StickY,I.DX,S.Run.Stock[5]);
        if(Frames==116)S.Quit=true;
        return;
    }
    if(FParse::Param(FCommandLine::Get(),TEXT("RailCrewTest"))){
        auto& S=*Core;
        if(Frames==70&&FParse::Param(FCommandLine::Get(),TEXT("RailNetHost"))){
            S.Run.Cars.Reset();S.Run.Stock[2]=S.Run.Stock[3]=30;
            S.CrewMenu=0;
            S.Menu(5);S.Row=8;S.Choose(1);
            S.CrewInputAction(14);S.CrewInputAction(14);
            S.Run.Clock=32;
            S.CrewInputAction(11);
            S.Run.Mud=.54f;
            for(int J=0;J<5;J++)S.HitHouse(0,S.Sites[0].At);
            FRailRun Copy;
            bool Saved=S.Save(4)&&S.Load(4,Copy)&&Copy.Motor==2&&Copy.Ruins.Contains(0)&&Copy.Cars.Num()&&Copy.Cars[0].Kind==8;
            UE_LOG(LogTemp,Display,TEXT("CREW_TEST save=%d models=%d"),int(Saved),int(S.Models.Contains(TEXT("electric"))&&S.Models.Contains(TEXT("diesel"))&&S.Models.Contains(TEXT("car8"))));
        }
        if(S.Linked&&!S.Guest){
            if(Frames==107)Tap(EKeys::F2);
            if(Frames==139)Tap(EKeys::Escape);
            if(Frames==150){
                S.Aboard=false;S.Player=S.OnTrain(S.Run.Train,-5.7f,6.f,0);S.Yaw=-90;S.Pitch=0;
            }
            if(Frames>=150&&S.Log.Num()&&S.Log.Last().Text.Contains(TEXT("медвагоне"))){
                S.Player=S.OnTrain(S.Centre(0),0,0,S.Deck);
                if(Frames%10==0)S.Interact(true);
            }
        }
        if(S.Online()->TestReturn){
            if(Frames==70&&!S.Guest&&S.Page==0)S.CrewInputAction(6);
            return;
        }
        if(S.Linked&&S.Guest){
            if(Frames==163&&FParse::Param(FCommandLine::Get(),TEXT("RailReturnTest")))S.Run.Stock[2]=47;
            if(Frames==174&&FParse::Param(FCommandLine::Get(),TEXT("RailReturnTest"))){
                S.Online()->TestReturn=true;S.Disconnect();return;
            }
            if(Frames==25){
                S.CrewInputAction(13);
                S.Aboard=false;S.Player=S.OnTrain(S.Run.Train,-5.7f,3.8f,0);S.Yaw=90;S.Pitch=0;
                UE_LOG(LogTemp,Display,TEXT("CREW_TEST sync motor=%d med=%d ruins=%d"),S.Run.Motor,int(S.Has(8)),S.Run.Ruins.Num());
            }
            if(Frames==35)Tap(EKeys::Enter);
            if(Frames==38){Tap(EKeys::F);Tap(EKeys::B);Tap(EKeys::Enter);}
            if(Frames==55)Tap(EKeys::F3);
            if(Frames==70)Tap(EKeys::One);
            if(Frames==90)Signal(2,-1,TEXT(""),S.Player);
            if(Frames==116)S.Run.Health=0;
            if(Frames==160)UE_LOG(LogTemp,Display,TEXT("CREW_TEST final hp=%d down=%d car=%d"),int(S.Run.Health),int(S.Down),S.CarAt());
        }
    }
    if(FParse::Param(FCommandLine::Get(),TEXT("RailNetHost"))){
        if(Frames==32||Frames==65)Tap(EKeys::Enter);
        if(Frames==85)Tap(EKeys::F6);
        if(FParse::Param(FCommandLine::Get(),TEXT("RailDeviceTest"))){
            if(Frames==87)Tap(EKeys::Left);
            if(Frames>87&&Core->Page==16&&Core->Online()->Route==URailOnline::Epic&&Core->Online()->Available()&&Core->Code.IsEmpty()){
                Tap(EKeys::Enter);
            }
            return;
        }
        if(Frames==87){if(FParse::Param(FCommandLine::Get(),TEXT("RailLANTest")))Tap(EKeys::Right);for(int J=0;J<6;J++)Tap(EKeys::Five);Tap(EKeys::Enter);}
        return;
    }
    if(FParse::Param(FCommandLine::Get(),TEXT("RailNetGuest"))){
        if(GetWorld()->GetNetMode()==NM_Client)return;
        if(Frames==32)Tap(EKeys::F9);
        if(Frames==34){
            if(FParse::Param(FCommandLine::Get(),TEXT("RailDeviceTest")))Tap(EKeys::Left);
            if(FParse::Param(FCommandLine::Get(),TEXT("RailLANTest")))Tap(EKeys::Right);
            else if(FParse::Param(FCommandLine::Get(),TEXT("RailIPTest"))){
                for(auto K:{EKeys::One,EKeys::Two,EKeys::Seven,EKeys::Period,EKeys::Zero,EKeys::Period,EKeys::Zero,EKeys::Period,EKeys::One,EKeys::Tab})Tap(K);
            }
        }
        if(FParse::Param(FCommandLine::Get(),TEXT("RailDeviceTest")))return;
        if((Frames==40&&FParse::Param(FCommandLine::Get(),TEXT("RailIPTest")))||
           (Core->Online()->Results.Num()&&Core->Code.IsEmpty())){
            for(int J=0;J<6;J++)Tap(EKeys::Five);
            Tap(EKeys::Enter);
        }
        return;
    }
    if(Frames==32 || Frames==65) Tap(EKeys::Enter);
    if(Frames==100) P->InputKey(EKeys::W,IE_Pressed,1,false);
    if(Frames==139) Tap(EKeys::C);
    if(Frames==146) P->InputKey(EKeys::W,IE_Released,0,false);
    if(Frames==155) Tap(EKeys::E);
    if(Frames==170 || Frames==192) Tap(EKeys::I);
    if(Frames==206) Tap(EKeys::Escape);
}
void ARailEngine::Tick(float Dt)
{
    Super::Tick(Dt);
    auto* PC=Cast<ARailController>(Controller);
    if(!PC || !PC->IsLocalController())return;
    if(!Core)InitializeLocal();
    if(!Core || Materials.Num()!=7) return;
    auto* Hud=Cast<ARailHUD>(PC->GetHUD());
    if(!Hud) return;
    auto& I=PC->State;
    PC->GetViewportSize(I.W,I.H);
    if(I.W<=0||I.H<=0) return;
    float X=-1,Y=-1;
    PC->GetMousePosition(X,Y);
    I.X=FMath::RoundToInt(X); I.Y=FMath::RoundToInt(Y);
    I.Focus=FSlateApplication::Get().IsActive(); I.Dt=Dt;
#if PLATFORM_ANDROID
    I.Focus=1;
    if(!CheckRun)Core->TouchInput(I);
#endif
    ++Frames;
    if(CheckRun){Check(I);if(!Core->TouchUI&&!FParse::Param(FCommandLine::Get(),TEXT("RailNetHost"))&&!FParse::Param(FCommandLine::Get(),TEXT("RailNetGuest")))Core->Preview(Frames);}
    FRailFrame F{};
    bool Running=Core->Tick(I,F);
    FMemory::Memzero(I.Press);PC->Events=0;
    I.DX=I.DY=0;
    if(!Running)
    {
        UKismetSystemLibrary::QuitGame(this,PC,EQuitPreference::Quit,false);
        return;
    }
    Hud->Session=Core;
    PC->Cursor(F.Has(0));
    Present(F,Hud);
    if(CheckRun)
    {
        if(Frames==27||Frames==52||Frames==86||Frames==130||Frames==151||Frames==180||Frames==220||Frames==249||Frames==281||Frames==313||Frames==344||Frames==376||Frames==408||Frames==440||Frames==472||(Frames>=501&&Frames<=1320&&(Frames-501)%24==0))
        {
            UE_LOG(LogTemp,Display,TEXT("RAIL_TEST %d page=%d panel=%d train=%d speed=%.1f vertices=%u dt=%.3f"),Frames,F.Page,F.Panel,F.Has(14),F.Look.Z,F.End[3],Dt);
            FScreenshotRequest::RequestScreenshot(FString::Printf(TEXT("Port%d.png"),Frames),false,false);
        }
        int Limit=FParse::Param(FCommandLine::Get(),TEXT("RailNetHost"))?1800:1330;
        if(FParse::Param(FCommandLine::Get(),TEXT("RailPairTest")))Limit=6300;
        if(FParse::Param(FCommandLine::Get(),TEXT("RailNetGuest"))&&Core->Linked)Limit=180;
        if(FParse::Param(FCommandLine::Get(),TEXT("RailCrewTest"))&&FParse::Param(FCommandLine::Get(),TEXT("RailNetHost")))Limit=2150;
        if(FParse::Param(FCommandLine::Get(),TEXT("RailReturnTest"))&&FParse::Param(FCommandLine::Get(),TEXT("RailNetHost")))Limit=2850;
        if(Frames==Limit) UKismetSystemLibrary::QuitGame(this,PC,EQuitPreference::Quit,false);
    }
}

TArray<FRailSession::FButton> FRailSession::TouchButtons(float W,float H)const
{
    namespace K=RailKey;
    TArray<FButton> List;
    if(Page==1||CrewMenu||Down)return List;
    const float Mid=W*.5f;
    if(Page!=2||Panel||Cut>0){
        if(Page!=0)List.Add({Mid,45,-1,TEXT("Назад")});
        return List;
    }
    List.Add({Mid-232,55,-1,TEXT("Меню")});
    List.Add({Mid-116,55,K::Bag,TEXT("Рюкзак")});
    List.Add({Mid,55,K::Map,TEXT("Карта")});
    List.Add({Mid+116,55,K::Crew,TEXT("Экипаж")});
    List.Add({Mid+232,55,Linked?K::Leave:K::Host,Linked?TEXT("Выйти"):TEXT("Сеть")});
    List.Add({Mid-59,H-67,K::Eat,TEXT("Еда")});
    List.Add({Mid+59,H-67,K::Drink,TEXT("Вода")});
    List.Add({W-165,H-181,Aboard?K::Horn:K::Shoot,Aboard?TEXT("Гудок"):TEXT("Огонь"),69});
    List.Add({W-87,H-66,Aboard?K::View:K::Jump,Aboard?TEXT("Камера"):TEXT("Прыжок"),50});
    List.Add({W-300,H-103,K::Use,Aboard?TEXT("Выйти"):TEXT("Действие"),61});
    List.Add({W-302,H-247,Aboard?K::Reverse:K::Torch,Aboard?TEXT("Реверс"):TEXT("Фонарь"),50});
    if(Aboard)List.Add({W-143,H-326,K::Switch,TEXT("Стрелка"),50});
    else if(!Guest&&GapToTrain()<6&&Speed<.1f)List.Add({W-143,H-326,K::Build,TEXT("Верстак"),50});
    if(!Guest&&Speed<.1f&&(GapToTrain()<7||CarAt()>=0))List.Add({Mid+177,H-67,K::Manage,TEXT("Состав")});
    if(Linked)List.Add({Mid-177,H-67,K::Voice,TEXT("Голос")});
    return List;
}
void FRailSession::TouchInput(FRailInput& I)
{
    auto* PC=CastChecked<ARailController>(Owner->GetController());
    FVector2D Points[10];
    for(int J=0;J<10;J++){
        bool Active=false;
        PC->GetInputTouchState(ETouchIndex::Type(J),Points[J].X,Points[J].Y,Active);
        if(!Active)Points[J]=FVector2D(-1,-1);
    }
    TouchFrame(I,PC->Events,Points);
}
void FRailSession::TouchFrame(FRailInput& I,int32& Count,const FVector2D* Points)
{
    FRailLayout L(I.W,I.H,Page);
    const auto Buttons=TouchButtons(L.W,L.H);
    const bool Game=Page==2&&!Panel&&Cut<=0&&!CrewMenu&&!Down;
    I.StickX=I.StickY=0;TouchPressed=0;
    FMemory::Memzero(I.Held);
    // Drop synthetic mouse clicks generated by Android for the same touch.
    int Kept=0;
    for(int J=0;J<Count;J++)if(I.Press[J]!=1)I.Press[Kept++]=I.Press[J];
    Count=Kept;FMemory::Memzero(I.Press+Count,64-Count);
    auto Tap=[&](int Key){if(Count<64)I.Press[Count++]=Key;};
    if(!Game||(StickFinger>=0&&Points[StickFinger].X<0)){
        StickFinger=-1;StickCap=FVector2D::ZeroVector;
    }
    for(int J=0;J<10;J++){
        int& Role=TouchRole[J];
        if(Points[J].X<0){Role=0;continue;}
        FVector2D P=Points[J]/L.Scale;
        if(!Role){
            Fingers[J]=P;
            const auto* Button=Buttons.FindByPredicate([&](const FButton& B){return B.Hit(P);});
            if(Button){
                Role=Button->Action<0?1:10+Button->Action;
                Tap(Button->Action<0?27:Keys[Button->Action]);
            }else if(!Game){Role=2;Tap(1);}
            else if(StickFinger<0&&P.X<375&&P.Y>L.H-383){
                StickFinger=J;Role=3;
                StickBase={FMath::Clamp(P.X,130.f,250.f),FMath::Clamp(P.Y,L.H-248,L.H-133)};
            }else Role=4;
        }
        if(!Game&&Role!=2){Role=1;continue;}
        if(Role==2&&!Game){I.X=Points[J].X;I.Y=Points[J].Y;I.Held[1]=1;}
        if(Role==3&&StickFinger==J){
            FVector2D D=P-StickBase;
            if(Aboard)D.X=0;
            const float Radius=D.Size();
            const FVector2D Unit=D.GetSafeNormal();
            StickCap=Unit*FMath::Min(Radius,84.f);
            const float Power=FMath::Clamp((Radius-10.f)/74.f,0.f,1.f);
            I.StickX=Unit.X*Power;I.StickY=-Unit.Y*Power;
        }
        if(Role>=10){
            int Action=Role-10;
            TouchPressed|=1ull<<Action;
            if(Action==RailKey::Voice)I.Held[Keys[Action]]=1;
            if(Action==RailKey::Shoot&&!Aboard&&Flash<=0&&!I.Press[0])Tap(Keys[Action]);
        }
        if(Role==4||Role==10+RailKey::Shoot){
            I.DX+=(P.X-Fingers[J].X)*1.32f;
            I.DY+=(P.Y-Fingers[J].Y)*1.32f;
        }
        Fingers[J]=P;
    }
}
