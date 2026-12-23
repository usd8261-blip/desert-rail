#pragma once
#include "CoreMinimal.h"

struct FRailInput
{
    int32 W,H,X,Y;
    float DX,DY,Dt,StickX,StickY;
    uint32 Focus;
    uint8 Held[256], Press[64];
};
struct FRailFrame
{
    const FVector* Position;
    const uint64* Basis;
    const FColor* Colors;
    const FVector2D* UV;
    uint32 End[4];
    struct FChannels {float X,Y,Z,W;};
    FChannels Eye,Look,Train,Weather,Clock,World,Tunnel,Lake,Light,Station,Houses[3],Bulbs[4],Grading,Story;
    uint32 Flags;
    int32 Page;
    uint32 Wagons,Panel;
    bool Has(int32 Bit) const {return (Flags & (1u<<Bit))!=0;}
};
