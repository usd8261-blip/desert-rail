#include "RailSession.h"
#include "RailMode.h"
#include "Engine/World.h"

namespace {
// Forward kinematics. Each bone stores its world transform in metres.
// Skin rings blend the two neighbouring bone frames across the joint.
struct FRailRig {
    FTransform Pose[32];
    int Count=0;
    int Bone(int Parent,FVector Offset,float ArmPitch=0,float Yaw=0,float Roll=0){
        FTransform Local(FRotator(ArmPitch,Yaw,Roll),Offset);
        Pose[Count]=Parent<0?Local:Local*Pose[Parent];
        return Count++;
    }
};
}
void FRailSession::Figure(ARailEngine* Peer,FVector At)
{
    const bool Walking=Peer->Walking&&!Peer->InCab&&!Peer->Unconscious;
    const float Dt=FMath::Min(.08f,Owner->GetWorld()->DeltaTimeSeconds);
    Peer->Stride=FMath::FInterpTo(Peer->Stride,Walking?1.f:0.f,Dt,13);
    const float Cycle=Time*10+Peer->Seat;
    const float Step=Peer->Stride*FMath::Sin(Cycle);
    const float Bob=.044f*FMath::Abs(Step)+.004f*FMath::Sin(Time*2.7f);
    const int Gesture=Peer->GestureEnd>Time?Peer->Gesture:0;
    const float Weight=FMath::Clamp(FMath::Min(Peer->GestureEnd-Time,Time-Peer->GestureEnd+2.6f)*5,0.f,1.f);
    const FColor Coat[]={FColor(48,85,110),FColor(205,214,199),FColor(176,100,47),FColor(74,99,63)};
    FColor Cloth=Coat[Peer->Profession],Boot(51,39,33),Pants(44,55,61),Leather(99,64,43),Skin(196,139,104),Trim(221,171,85);
    FRailRig Rig;
    const int Root=Rig.Bone(-1,At-FVector(Origin,0,0)+FVector(0,0,Peer->Unconscious?.27f:.94f+Bob),
        Peer->Unconscious?90:0,Peer->InCab?Heading(Run.Train):Peer->CrewYaw);
    const int Chest=Rig.Bone(Root,{0,0,.135f},-5*Peer->Stride,8*Step);
    const int Head=Rig.Bone(Chest,{.018f,0,.56f},3*Peer->Stride,-6*Step);
    auto& Layer=Layers[0];
    const int Sides=FVector::DistSquared(Eye,At)>33*33?6:12;
    auto SkinPart=[&](int Bone,FVector Center,FVector Radius,FColor Color,int Child=-1,float Blend=0.f){
        auto Transform=[&](FVector P,float T){
            FVector V=Rig.Pose[Bone].TransformPosition(P);
            if(Child<0||T>=0)return V;
            FVector Joint=Rig.Pose[Bone].InverseTransformPosition(Rig.Pose[Child].GetLocation());
            return FMath::Lerp(V,Rig.Pose[Child].TransformPosition(P-Joint),Blend*T*T);
        };
        FVector Prev[12],Next[12];
        int Segments=Sides==6?4:7;
        for(int I=0;I<=Segments;I++){
            float U=float(I)/Segments,T=U*2-1;
            float Factor=FMath::Sqrt(FMath::Max(.0001f,1-T*T*T*T));
            for(int J=0;J<Sides;J++){
                float A=J*2*PI/Sides;
                Next[J]=Transform(Center+Radius*FVector(Factor*FMath::Cos(A),Factor*FMath::Sin(A),T),T);
            }
            if(I)for(int J=0;J<Sides;J++){
                int K=(J+1)%Sides;
                FVector N=((Prev[K]-Prev[J])^(Next[J]-Prev[J])).GetSafeNormal();
                for(auto V:{Prev[J],Prev[K],Next[K],Prev[J],Next[K],Next[J]}){
                    Layer.Vertex(V,N,Color,Color==Cloth||Color==Pants?-12:0);
                    FVector UV=Rig.Pose[Bone].InverseTransformPosition(V);
                    if(Color==Cloth||Color==Pants)Layer.T.Last()=FVector2D(-12+(UV.X+UV.Y)/256,UV.Z);
                }
            }
            for(int J=0;J<Sides;J++)Prev[J]=Next[J];
        }
    };
    SkinPart(Root,{0,0,.005f},{.145f,.19f,.126f},Pants);
    SkinPart(Chest,{0,0,.175f},{.157f,.231f,.286f},Cloth);
    SkinPart(Chest,{0,0,-.013f},{.165f,.215f,.046f},Leather);
    SkinPart(Chest,{-.169f,0,.206f},{.086f,.168f,.196f},Leather);
    SkinPart(Chest,{-.208f,0,.3f},{.059f,.17f,.066f},Boot);
    SkinPart(Chest,{0,0,.43f},{.086f,.081f,.094f},Skin);
    SkinPart(Head,{0,0,.01f},{.121f,.106f,.151f},Skin);
    SkinPart(Head,{-.048f,0,.067f},{.095f,.118f,.127f},Boot);
    SkinPart(Head,{0,0,.139f},{.14f,.129f,.068f},Cloth);
    SkinPart(Head,{.102f,0,.092f},{.112f,.13f,.016f},Pants);
    SkinPart(Head,{.115f,0,0},{.028f,.019f,.035f},Skin);
    SkinPart(Head,{.11f,0,-.055f},{.01f,.041f,.009f},Leather);
    if(Peer->Profession==1){
        SkinPart(Chest,{.152f,.095f,.27f},{.016f,.051f,.014f},FColor::Red);
        SkinPart(Chest,{.152f,.095f,.27f},{.017f,.014f,.055f},FColor::Red);
    }
    for(int S:{-1,1}){
        SkinPart(Head,{.111f,S*.047f,.035f},{.013f,.012f,.011f},Boot);
        SkinPart(Head,{0,S*.105f,.008f},{.023f,.019f,.039f},Skin);
        SkinPart(Chest,{.121f,S*.097f,.145f},{.034f,.028f,.161f},Leather);
        SkinPart(Chest,{.144f,S*.107f,.18f},{.023f,.039f,.024f},Trim);
        int Thigh=Rig.Bone(Root,{0,S*.106f,-.027f},S*Step*31-6*Peer->Stride);
        int Shin=Rig.Bone(Thigh,{0,0,-.414f},Peer->Stride*(19+19*S*FMath::Cos(Cycle)));
        int Foot=Rig.Bone(Shin,{0,0,-.407f},-S*Step*17);
        SkinPart(Thigh,{0,0,-.19f},{.101f,.096f,.253f},Pants,Shin,.8f);
        SkinPart(Shin,{0,0,-.167f},{.082f,.081f,.233f},Pants);
        SkinPart(Shin,{0,0,-.32f},{.086f,.087f,.112f},Boot);
        SkinPart(Foot,{.054f,0,-.017f},{.148f,.088f,.068f},Boot);
        float ArmPitch=S*Step*27,Elbow=-14,Spread=8;
        if(Gesture&&(S>0||Gesture>=5)){
            float Wave=FMath::Sin(Time*8);
            float Upper[]={0,-87,-86,-86,-57,-109,-145};
            float Bend[]={0,-82,-11,0,-60+42*Wave,-54,-21};
            ArmPitch=FMath::Lerp(ArmPitch,Upper[Gesture],Weight);
            Elbow=FMath::Lerp(Elbow,Bend[Gesture],Weight);
            Spread+=Weight*(Gesture==1?21+17*Wave:Gesture>=5?32:2);
        }
        SkinPart(Chest,{0,S*.194f,.34f},{.104f,.105f,.097f},Cloth);
        int Arm=Rig.Bone(Chest,{0,S*.215f,.329f},ArmPitch,0,-S*Spread);
        int Fore=Rig.Bone(Arm,{0,0,-.316f},Elbow);
        int Hand=Rig.Bone(Fore,{0,0,-.258f});
        SkinPart(Arm,{0,0,-.12f},{.087f,.085f,.211f},Cloth,Fore,.9f);
        SkinPart(Fore,{0,0,-.095f},{.074f,.07f,.162f},Cloth);
        SkinPart(Fore,{0,0,-.219f},{.073f,.072f,.033f},Boot);
        SkinPart(Hand,{0,0,-.048f},{.052f,.055f,.095f},Skin);
        SkinPart(Hand,{.046f,0,-.034f},{.025f,.034f,.046f},Skin);
    }
}

// Timber and tiles fall under gravity,
// lose horizontal momentum at impact and settle in a deterministic pose.
void FRailSession::HitHouse(int Id,FVector HitAt)
{
    for(const auto& S:Sites)if(S.Id==Id&&S.Id>=0&&!S.Kind&&!Run.Ruins.Contains(Id)){
        if((S.At-HitAt).GetAbsMax()>10)return;
        if(++Damage.FindOrAdd(Id)<5)return;
        Damage.Remove(Id);Fell.Add(Id,Time);Run.Ruins.Add(Id);
        Marks.RemoveAll([Id](const FMark& M){return M.Id==-2-Id;});
        Audio(TEXT("shot"),false);
        if(Sandbox)UE_LOG(LogTemp,Display,TEXT("CREW_TEST collapse=%d"),Id);
        return;
    }
}
void FRailSession::Collapse(const FRailSite& S)
{
    const float* Start=Fell.Find(S.Id);
    float Age=Start?Time-*Start:5.f;
    FRandomStream Gen(Run.Seed+S.Id*997);
    for(int I=0;I<76;I++){
        bool Roof=I>=56;
        FVector N=I%4<2?FVector(I%2?1:-1,0,0):FVector(0,I%2?1:-1,0);
        FVector T=N^FVector::UpVector;
        FVector P=S.At+N*(Roof?Gen.FRandRange(1.f,4.f):4.f)+T*Gen.FRandRange(-4.f,4.f);
        float H=Roof?4.7f:Gen.FRandRange(.45f,3.8f);
        float AgeLocal=FMath::Max(0.f,Age-Gen.FRandRange(0.f,.28f));
        float Up=Gen.FRandRange(.2f,2.4f);
        float Land=(Up+FMath::Sqrt(Up*Up+19.62f*H))/9.81f;
        float After=FMath::Max(0.f,AgeLocal-Land);
        float Flight=FMath::Min(Land,AgeLocal);
        FVector V=N*Gen.FRandRange(-1.f,2.45f)+T*Gen.FRandRange(-1.3f,1.3f);
        P+=V*(Flight+.09f*(1-FMath::Exp(-5*After)));
        float Z=H+Flight*(Up-4.905f*Flight)+FMath::Max(0.f,After*(1.9f-4.905f*After));
        float W=Gen.FRandRange(.31f,1.12f),D=Gen.FRandRange(.24f,.72f);
        P.Z=Ground(P.X,P.Y)+Z+.125f+Gen.FRandRange(.01f,.16f);
        FRotator Rotation((Roof?4.f:90.f)*(1-Flight/Land),N.Rotation().Yaw+Flight*Gen.FRandRange(-115.f,115.f),Gen.FRandRange(-11.f,11.f)+FMath::Sin(Flight/Land*PI)*141.f);
        FVector A=Rotation.RotateVector({W,0,0}),B=Rotation.RotateVector({0,D,0}),C=Rotation.RotateVector({0,0,.108f});
        FColor Color=Roof?FColor(116,56,35):FColor(149,119,84);
        for(int Side:{1,-1}){
            FVector Q=P+C*Side;
            Face(Q-A-B,Q+A-B,Q+A+B,Q-A+B,Color);
            Q=P+A*Side;
            Face(Q-B-C,Q+B-C,Q+B+C,Q-B+C,Color);
            Q=P+B*Side;
            Face(Q-A-C,Q+A-C,Q+A+C,Q-A+C,Color);
        }
    }
}
