#pragma once
#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "GameFramework/GameStateBase.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/HUD.h"
#include "GameFramework/Pawn.h"
#include "RailBridge.h"
#include "RailMode.generated.h"

UCLASS()
class ARailWorld : public AGameStateBase
{
    GENERATED_BODY()
public:
    UPROPERTY(Replicated) TArray<uint8> Snapshot;
    virtual void GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& Out) const override;
};

UCLASS()
class ARailMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    ARailMode();
    FString JoinCode;
    virtual void PreLogin(const FString& Options,const FString& Address,const FUniqueNetIdRepl& UniqueId,FString& ErrorMessage) override;
};

UCLASS()
class ARailHUD : public AHUD
{
    GENERATED_BODY()
public:
    virtual void DrawHUD() override;
    UCanvas* Surface()const{return Canvas;}
    class FRailSession* Session=nullptr;
    UPROPERTY() TArray<class UTextureRenderTarget2D*> Mirrors;
    bool ShowMirrors=false;
};

UCLASS()
class ARailController : public APlayerController
{
    GENERATED_BODY()
public:
    FRailInput State{};
    int32 Events=0;
    virtual bool InputKey(FKey Key,EInputEvent Event,float Value,bool Pad) override;
    virtual bool InputAxis(FKey Key,float Delta,float Dt,int32 Count,bool Pad) override;
    virtual void FlushPressedKeys() override;
    void Cursor(bool Visible);
    bool Ready=false;
};

UCLASS()
class ARailEngine : public APawn
{
    GENERATED_BODY()
public:
    ARailEngine();
    UPROPERTY(Replicated) FString CrewNick;
    UPROPERTY(Replicated) FString CrewId;
    UPROPERTY(Replicated) int32 Profession=0;
    UPROPERTY(Replicated) bool Unconscious=false;
    UPROPERTY(Replicated) bool Walking=false;
    UPROPERTY(Replicated) int32 Seat=-1;
    UFUNCTION(Server,Reliable) void Identify(const FString& Nick,const FString& PublicId,int32 Job);
    UFUNCTION(Server,Reliable) void Signal(int32 Kind,int32 Arg,const FString& Line,FVector Point);
    UFUNCTION(NetMulticast,Reliable) void Relay(int32 Kind,int32 Arg,const FString& Line,FVector Point);
    UFUNCTION(Client,Reliable) void FirstAid(int32 Hp,int32 Car);
    int Gesture=0;
    float GestureEnd=0,SignalAt=-1,Stride=0,LastBreak=-1;
    FVector SmoothPos=FVector::ZeroVector;
    UPROPERTY(Replicated) FVector CrewPos;
    UPROPERTY(Replicated) float CrewYaw=0;
    UPROPERTY(Replicated) bool InCab=false;
    UFUNCTION(Server,Unreliable) void ReportPose(FVector P,float Yaw,bool Cab);
    UFUNCTION(Server,Reliable) void RequestAction(int Kind,int Id);
    UFUNCTION(Client,Reliable) void ReceiveItem(int Kind,int Id);
    virtual void GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& Out) const override;
    virtual void BeginPlay() override;
    virtual void EndPlay(const EEndPlayReason::Type Reason) override;
    virtual void Tick(float Dt) override;
private:
    void InitializeLocal();
    class FRailSession* Core=nullptr;
    UPROPERTY() class UCameraComponent* View;
    UPROPERTY() class URailMesh* Mesh;
    UPROPERTY() class URailMesh* Terrain;
    UPROPERTY() class UStaticMeshComponent* Sky;
    UPROPERTY() class UDirectionalLightComponent* Sun;
    UPROPERTY() class USkyLightComponent* Fill;
    UPROPERTY() class UExponentialHeightFogComponent* Dust;
    UPROPERTY() TArray<class USpotLightComponent*> Beams;
    UPROPERTY() TArray<class UPointLightComponent*> Lamps;
    UPROPERTY() TArray<class USceneCaptureComponent2D*> Rear;
    UPROPERTY() TArray<class UMaterialInstanceDynamic*> Materials;
    UPROPERTY() class USceneCaptureComponent2D* WetCamera;
    int32 Frames=0;
    bool CheckRun=false;
    void Present(const FRailFrame& F,ARailHUD* Hud);
    void Check(FRailInput& I);
};
