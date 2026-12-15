#pragma once
#include "CoreMinimal.h"

struct FRailInput
{
    int32 W,H,X,Y;
    float DX,DY,Dt;
    uint32 Focus;
    uint8 Held[256], Press[64];
};
struct FRailFrame
{
    const FVector* Position;
    const uint64* Basis;
    const FColor* Colors;
    const FVector2D* UV;
    const uint8* HUD;
    uint32 End[4];
    struct FChannels {float X,Y,Z,W;};
    FChannels Eye,Look,Train,Weather,Clock,World,Tunnel,Lake,Light,Station,Houses[3],Grading,Story;
    uint32 Flags;
    int32 Page;
    uint32 Wagons,Panel;
    bool Has(int32 Bit) const {return (Flags & (1u<<Bit))!=0;}
};
static_assert(sizeof(FRailInput)==352 && sizeof(FRailFrame)==312,"Rail ABI size changed");
extern "C" {
    __declspec(dllimport) void* rail_create(uint32,uint32,uint32);
    __declspec(dllimport) int32 rail_frame(void*,const FRailInput*,FRailFrame*);
    __declspec(dllimport) void rail_destroy(void*);
}
