#pragma once
#include "CoreMinimal.h"
#include "Components/MeshComponent.h"
#include "RailMesh.generated.h"

UCLASS()
class URailMesh : public UMeshComponent
{
    GENERATED_BODY()
public:
    virtual int32 GetNumMaterials() const override { return 4; }
    virtual FPrimitiveSceneProxy* CreateSceneProxy() override;
    virtual FBoxSphereBounds CalcBounds(const FTransform& Transform) const override;
    void Upload(const struct FRailFrame& Frame);
};
