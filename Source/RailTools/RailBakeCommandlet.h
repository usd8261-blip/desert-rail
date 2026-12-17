#pragma once
#include "CoreMinimal.h"
#include "Commandlets/Commandlet.h"
#include "RailBakeCommandlet.generated.h"

// Editor-only conversion of the material sources and the supplied family photo.
UCLASS()
class URailBakeCommandlet : public UCommandlet
{
    GENERATED_BODY()
public:
    URailBakeCommandlet();
    virtual int32 Main(const FString& Params) override;
};
