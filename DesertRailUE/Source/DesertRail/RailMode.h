#pragma once
#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/HUD.h"
#include "GameFramework/Pawn.h"
#include "RailBridge.h"
#include "RailMode.generated.h"

UCLASS()
class ARailMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    ARailMode();
};

UCLASS()
class ARailHUD : public AHUD
{
    GENERATED_BODY()
public:
    virtual void DrawHUD() override;
    void Update(const uint8* Data,int W,int H);
    UPROPERTY() UTexture2D* Overlay;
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
    virtual void BeginPlay() override;
    virtual void EndPlay(const EEndPlayReason::Type Reason) override;
    virtual void Tick(float Dt) override;
private:
    void* Core=nullptr;
    UPROPERTY() class UCameraComponent* View;
    UPROPERTY() class URailMesh* Mesh;
    UPROPERTY() class UStaticMeshComponent* Sky;
    UPROPERTY() class UDirectionalLightComponent* Sun;
    UPROPERTY() class USkyLightComponent* Fill;
    UPROPERTY() class UExponentialHeightFogComponent* Dust;
    UPROPERTY() TArray<class USpotLightComponent*> Beams;
    UPROPERTY() TArray<class UPointLightComponent*> Lamps;
    UPROPERTY() TArray<class USceneCaptureComponent2D*> Rear;
    UPROPERTY() TArray<class UMaterialInstanceDynamic*> Materials;
    int32 Frames=0;
    bool CheckRun=false;
    void Present(const FRailFrame& F,ARailHUD* Hud);
    void Check(FRailInput& I);
};
