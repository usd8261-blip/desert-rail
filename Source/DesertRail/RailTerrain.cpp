#include "RailSession.h"
#include "RailMesh.h"

// Samples are keyed in absolute metres. Moving the rendering origin must not
// change either the route or a previously visited patch of ground.
namespace RailLand
{
constexpr int Cell=4;
// site2 has a 12 m descent. The chamber below the surface has its own ceiling.
float BunkerOffset(float X){return FMath::Abs(FMath::Fmod(X,4560.f)-1440.f);}
bool Ramp(float X,float Y){return Y>=16&&Y<28&&BunkerOffset(X)<4;}
float Smooth(float V){V=FMath::Clamp(V,0.f,1.f);return V*V*(3-2*V);}
float Random(uint64 Seed,int X,int Y)
{
    uint64 V=Seed^(uint64(X)*0x9e3779b97f4a7c15ull)^(uint64(Y)*0xd1b54a32d192ed03ull);
    V=(V^(V>>30))*0xbf58476d1ce4e5b9ull;
    V=(V^(V>>27))*0x94d049bb133111ebull;
    return float((V^(V>>31))>>40)/16777216.f;
}
float Noise(uint64 Seed,int I,int J,int Size)
{
    int X=I/Size-(I%Size<0),Y=J/Size-(J%Size<0);
    float U=Smooth(float(I-X*Size)/Size),V=Smooth(float(J-Y*Size)/Size);
    float A=FMath::Lerp(Random(Seed,X,Y),Random(Seed,X+1,Y),U);
    float B=FMath::Lerp(Random(Seed,X,Y+1),Random(Seed,X+1,Y+1),U);
    return FMath::Lerp(A,B,V);
}
struct FRow
{
    int Index;
    uint64 Seed;
    float West=28,East=28,Rock,Snow,Canyon,Marsh,Rim;
    FRow(int J,int RouteSeed,float WestEdge,float EastEdge):Index(J),Seed(uint32(RouteSeed))
    {
        const int Distance=J*Cell;
        float D=float((Distance%2280+2280)%2280);
        const int LongD=(Distance%4560+4560)%4560;
        Rock=Smooth((Noise(Seed^172,7,J,80)-.32f)*3.2f);
        Canyon=Smooth((D-850)/110)*Smooth((1420-D)/110);
        Snow=Smooth((D-1730)/120)*Smooth((2280-D)/88);
        Marsh=Smooth((D-1310)/100)*Smooth((1870-D)/100);
        Rim=Distance>=0?FMath::Abs(D-1196)-48:1000;
        West-=WestEdge;East+=EastEdge;
        // Feather the shoulders rather than creating a vertical step at the
        // ends of the level pads under towns, lakes, and station platforms.
        auto Pad=[](float& Side,float Offset,float Length,float Width){
            Side=FMath::Max(Side,Width*Smooth(1-(FMath::Abs(Offset)-Length)/60));
        };
        if(Distance<0)return;
        Pad(West,D-967,19,42);Pad(West,D-2140,19,42);
        Pad(East,Distance-404,33,119);
        Pad(East,D-404,18,102);
        Pad(East,LongD-144,80,128);
        Pad(East,LongD-2230,22,50);
        for(int P:{1040,1440,1696,1960,2424,3320})Pad(East,LongD-P,46,80);
    }
    float Sample(int I)const
    {
        float Y=I*Cell;
        float D=FMath::Abs(Y)-(I<0?West:East);
        // The deck stays level while the gorge continues below the piers.
        // Narrow ridges break up both banks away from the rail alignment.
        if(Rim<0){
            float Across=FMath::Abs(Y);
            float Shift=Smooth((Across-6)/28);
            float Cliff=Noise(Seed^243,I,Index,5);
            float Bank=Noise(Seed^539,I,Index,11);
            float Inset=Shift*(5+Bank*15+4*Cliff);
            float Drop=Smooth((-Rim-Inset)/(12+12*Cliff));
            float Bottom=50-Shift*(Bank*12+4*Cliff);
            float Cut=Drop*Bottom;
            float Outcrop=Shift*(1-Drop)*(8*Bank+Cliff*5);
            return Outcrop-Cut;
        }
        if(D<=0)return 0;
        float Edge=Smooth((FMath::Max(Rim,FMath::Abs(Y)-86)-4)/32);
        if(Edge==0)return 0;
        float Hills=Noise(Seed,I,Index,11);
        float Fine=Noise(Seed^31,I,Index,4);
        float Crest=1-FMath::Abs(2*Noise(Seed^53,I+FMath::FloorToInt(Index*.25f),Index,8)-1);
        float Sand=1.1f+7*Hills+5*Crest*Crest+Fine;
        float Mesa=Smooth((Hills+.17f*Fine-.44f)*4.7f);
        float Stone=1+3*Fine+Mesa*(16+9*Hills);
        float Far=Smooth((D-21)/65)*Noise(Seed^122,I,Index,19)*29;
        float Ridge=(FMath::Lerp(Sand,Stone,Rock)+Far)*(1-.86f*Marsh);
        float Rise=Snow*(Hills*36+Far*1.25f)+Canyon*(9+Mesa*24);
        return Edge*Smooth(D/24)*(Ridge+Rise);
    }
};
}
void FRailSession::Clearance(float D,float& West,float& East)const
{
    West=East=0;
    for(float Offset:{-8.f,0.f,8.f}){
        float A=Rail(D+Offset),B=Rail(D+Offset,true);
        West=FMath::Min(West,FMath::Min(A,B));East=FMath::Max(East,FMath::Max(A,B));
    }
}
float FRailSession::Ground(float X,float Y)const
{
    using namespace RailLand;
    if(Ramp(X,Y))return (16-Y)/3.f;
    if(Y>=28&&Y<48&&BunkerOffset(X)<8)return -4.f;
    if(FMath::Abs(Y)<6)return 0;
    if(FMath::Abs(Y)<28&&(X<0||FMath::Abs(FMath::Fmod(X,2280.f)-1196)>=48))return 0;
    int J=FMath::FloorToInt(X/Cell),I=FMath::FloorToInt(Y/Cell);
    float S=X/Cell-J,T=Y/Cell-I,W,E;
    Clearance(J*Cell,W,E);FRow A(J,Run.Seed,W,E);
    Clearance((J+1)*Cell,W,E);FRow B(J+1,Run.Seed,W,E);
    float P=B.Sample(I),Q=A.Sample(I+1);
    // Matches the B-C diagonal in UploadGround, including negative cells.
    if(S+T<=1)return A.Sample(I)*(1-S-T)+P*S+Q*T;
    return B.Sample(I+1)*(S+T-1)+P*(1-T)+Q*(1-S);
}
void FRailSession::UploadGround(URailMesh* Mesh,bool Hidden)
{
    using namespace RailLand;
    FRailFrame Frame{};
    if(Hidden){
        if(GroundRadius){Mesh->Upload(Frame);GroundRadius=0;}
        return;
    }
    int Radius=(Options[0]+63)/Cell;
    FIntPoint CentreCell(FMath::RoundToInt(Eye.X/Cell),FMath::RoundToInt(Eye.Y/Cell));
    if(Radius==GroundRadius&&GroundSeed==Run.Seed&&GroundOrigin==Origin&&
       FMath::Abs(CentreCell.X-GroundCentre.X)<6&&FMath::Abs(CentreCell.Y-GroundCentre.Y)<6)return;
    GroundRadius=Radius;GroundSeed=Run.Seed;GroundOrigin=Origin;GroundCentre=CentreCell;
    const int Width=Radius*2+1;
    TArray<FVector> Grid;
    Grid.SetNumUninitialized(Width*Width);
    for(int A=0;A<Width;++A){
        int J=CentreCell.X+A-Radius;
        float W,E;Clearance(J*Cell,W,E);FRow Strip(J,Run.Seed,W,E);
        for(int B=0;B<Width;++B){
            int I=CentreCell.Y+B-Radius;
            Grid[A*Width+B]=FVector(J*Cell-Origin,I*Cell,Strip.Sample(I));
        }
    }
    auto& L=GroundBuffer;L.Clear();
    auto Triangle=[&L](FVector A,FVector B,FVector C){
        FVector N=((B-A)^(C-A)).GetSafeNormal();
        float Steep=1-N.Z;
        float Rock=Smooth((Steep-.035f)*3.8f);
        auto Add=[&](FVector Point){
            float Strata=FMath::Sin(Point.Z*1.18f)+.6f*FMath::Sin(Point.Z*.49f);
            float Tint=Rock*(Strata*9-19);
            FColor Sand(194+Tint,145+Tint-Rock*19,86+Tint*.6f);
            L.Vertex(Point,N,Sand,Rock>.58f?-2:-1);
        };
        Add(A);Add(B);Add(C);
    };
    for(int J=0;J<Width-1;J++){
        for(int I=0;I<Width-1;I++){
            int K=J*Width+I;
            if(Ramp(Grid[K].X+Origin+Cell/2,Grid[K].Y+Cell/2))continue;
            Triangle(Grid[K],Grid[K+Width],Grid[K+1]);
            Triangle(Grid[K+Width+1],Grid[K+1],Grid[K+Width]);
        }
    }
    Frame.Position=L.P.GetData();Frame.Basis=L.B.GetData();Frame.Colors=L.C.GetData();Frame.UV=L.T.GetData();
    for(auto& End:Frame.End)End=L.P.Num();
    Mesh->Upload(Frame);
}
void FRailSession::TestGround()const
{
    float MaxH=0,TrackError=0,PadError=0;
    int Raised=0;
    for(int X=0;X<9120;X+=3){
        for(bool Left:{false,true})for(float Side:{-4.f,0.f,4.f})
            TrackError=FMath::Max(TrackError,Ground(X,Rail(X,Left)+Side));
        for(float Y:{-142.5f,-71.3f,57.5f,121.2f}){
            float H=Ground(X+.5f,Y);Raised+=H>2;MaxH=FMath::Max(MaxH,H);
        }
    }
    for(int X=380;X<427;X++)for(int Y=75;Y<105;Y++)PadError=FMath::Max(PadError,Ground(X,Y));
    for(auto& S:Sites)if(S.Kind<10)for(int A:{-4,4})for(int B:{-4,4})
        PadError=FMath::Max(PadError,Ground(S.At.X+A,S.At.Y+B));
    UE_LOG(LogTemp,Display,TEXT("NATIVE_GROUND raised=%d max=%.1f rail=%.4f pads=%.4f"),Raised,MaxH,TrackError,PadError);
    if(Raised<3000||MaxH<40||TrackError>.001f||PadError>.001f)
        UE_LOG(LogTemp,Error,TEXT("Terrain clearance failed"));
}