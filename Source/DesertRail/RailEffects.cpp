#include "RailSession.h"

// Metres, seconds. Smoke is emitted into world space, including on curves and in reverse.
void FRailSession::UpdateEffects(float Dt)
{
    float V=Run.Reverse?-Speed:Speed;
    float H=Heading(Run.Train);
    float Power=FMath::Clamp(Speed/25.f,0.f,1.f);
    float Turn=FMath::DegreesToRadians(FMath::FindDeltaAngleDegrees(LastHeading,H));
    FVector2D Kick(FMath::Clamp(V-LastSpeed,-1.2f,1.2f),FMath::Clamp(V*Turn,-.72f,.72f));
    SwingRate+=Kick*4.3f;
    SwingRate+=(FVector2D(FMath::Sin(Time*6.4f),FMath::Sin(Time*4.8f))*Power*76-Swing*17-SwingRate*1.65f)*Dt;
    Swing+=SwingRate*Dt;
    Swing.X=FMath::Clamp(Swing.X,-20.f,20.f);
    Swing.Y=FMath::Clamp(Swing.Y,-20.f,20.f);
    LastSpeed=V;LastHeading=H;
    const FVector Stack=OnTrain(Run.Train,4.28f,0,Run.Motor?4.77f:5.27f);
    for(int I=Clouds.Num()-1;I>=0;--I){
        auto& C=Clouds[I];
        C.Age+=Dt;
        if(C.Age>=C.Life||FVector::DistSquared(C.At,Stack)>130*130){Clouds.RemoveAtSwap(I);continue;}
        C.At+=C.Velocity*Dt;
        C.Velocity.X*=1-Dt*.95f;
        C.Velocity.Y+=Dt*.51f;
    }
    ExhaustDelay-=Dt;
    if(Run.Motor==2||(Run.Fuel<=0&&Speed<.1f)){ExhaustDelay=0;return;}
    while(ExhaustDelay<=0){
        float Age=-ExhaustDelay;
        float Seed=FMath::FRand();
        FVector Ahead=FRotator(0,H,0).Vector();
        FVector Air=Ahead*(.26f*V-1.08f)+FVector(0,Seed-.48f,1.62f+Power*1.46f+.58f*Seed);
        Clouds.Add({Stack+(Air-Ahead*V)*Age,Air,Age,2.95f-.82f*Power,(.8f+.46f*Seed)*(1+Power*.43f),Seed});
        ExhaustDelay+=.084f/(1+5.4f*Power);
    }
}
void FRailSession::Pendants(FVector At,FRotator R,bool Moving)
{
    for(float S:{-1.f,1.f}){
        FVector Pin=At+R.RotateVector({S*2.08f,0,4.83f});
        FRotator Rotation=R;
        if(Moving){
            Rotation.Pitch+=Swing.X*(1+S*.09f);
            Rotation.Roll+=Swing.Y+Speed*.11f*FMath::Sin(Time*5+S*1.35f);
        }
        Model(TEXT("pendant"),Pin,Rotation);
        BulbPositions.Add(Pin+Rotation.RotateVector({0,0,-.89f}));
    }
}
void FRailSession::DrawEffects(FRailFrame& F)
{
    BulbPositions.Sort([this](FVector A,FVector B){return FVector::DistSquared(A,Eye)<FVector::DistSquared(B,Eye);});
    for(int I=0;I<FMath::Min(4,BulbPositions.Num());++I){
        FVector P=BulbPositions[I];
        F.Bulbs[I]={Base(P.X)*100,P.Y*100,P.Z*100,310.f};
    }
    Marks.RemoveAll([&](const FMark& M){return Time-M.Born>180.f;});
    for(const auto& M:Marks)DrawMark(M);
    Clouds.Sort([this](const FCloud& A,const FCloud& B){return FVector::DistSquared(A.At,Eye)>FVector::DistSquared(B.At,Eye);});
    auto& L=Layers[3];
    for(const auto& C:Clouds){
        float Age=C.Age/C.Life;
        float Size=(.34f+Age*2.7f)*C.Size;
        FVector N=(Eye-C.At).GetSafeNormal();
        FVector Right=(N^FVector::UpVector).GetSafeNormal();
        if(Right.IsNearlyZero())Right=FVector::RightVector;
        FVector Up=Right^N;
        FVector P=C.At-FVector(Origin,0,0);
        auto Corner=[&](int X,int Y){
            FVector Point=P+(Right*X+Up*Y)*Size;
            L.Vertex(Point,N,FColor(X>0?255:0,Y>0?255:0,uint8(C.Seed*255)),20);
            L.T.Last().Y=Age;
        };
        Corner(-1,-1);Corner(1,-1);Corner(1,1);
        Corner(-1,-1);Corner(1,1);Corner(-1,1);
    }
}

// Use the previous visible opaque triangles. The dynamic scene has no UE collision
// bodies. SolidEnd excludes the first-person model, walkers and existing marks.
FRailSession::FTrace FRailSession::TraceSurface(FVector Start,FVector Dir,float Range)const
{
    const FVector Offset(Origin,0,0);
    const FVector RayStart=(Start-Offset)*100;
    const FVector End=RayStart+Dir*(Range*100);
    const FVector Lo=RayStart.ComponentMin(End),Hi=RayStart.ComponentMax(End);
    FTrace Best{Start+Dir*Range,FVector::ZeroVector,Range,-1};
    auto Scan=[&](const FRailLayer& L,int Count,bool Terrain){
        const auto* Vert=L.P.GetData();
        for(int I=0;I+2<Count;I+=3){
            const auto& A=Vert[I];const auto& B=Vert[I+1];const auto& C=Vert[I+2];
            if(FMath::Min3(A.X,B.X,C.X)>Hi.X||FMath::Max3(A.X,B.X,C.X)<Lo.X||
               FMath::Min3(A.Y,B.Y,C.Y)>Hi.Y||FMath::Max3(A.Y,B.Y,C.Y)<Lo.Y||
               FMath::Min3(A.Z,B.Z,C.Z)>Hi.Z||FMath::Max3(A.Z,B.Z,C.Z)<Lo.Z)continue;
            FVector E=B-A,G=C-A,Q=Dir^G;
            float Det=E|Q;
            if(FMath::Abs(Det)<.00001f)continue;
            FVector T=RayStart-A;
            float U=(T|Q)/Det;
            if(U<0||U>1)continue;
            FVector R=T^E;
            float V=(Dir|R)/Det;
            if(V<0||V+U>1)continue;
            float D=(G|R)*.01f/Det;
            if(D<=.025f||D>=Best.Distance)continue;
            FVector Normal=(E^G).GetSafeNormal();
            if((Normal|Dir)>0)Normal=-Normal;
            Best={Start+Dir*D,Normal,D,-1};
            if(!Terrain)for(const auto& Body:Bodies)if(I>=Body.First&&I<Body.End){Best.Body=Body.Id;break;}
        }
    };
    Scan(Layers[0],SolidEnd,false);
    Scan(GroundBuffer,GroundBuffer.P.Num(),true);
    return Best;
}
void FRailSession::Stain(FTrace Impact,bool Blood)
{
    if(Impact.Normal.IsNearlyZero())return;
    if(Impact.Body>=0)for(const auto& Body:Bodies)if(Body.Id==Impact.Body){
        Impact.At=Body.Rot.UnrotateVector(Impact.At-Body.At);
        Impact.Normal=Body.Rot.UnrotateVector(Impact.Normal);
        break;
    }
    if(Marks.Num()>=96)Marks.RemoveAt(0);
    Marks.Add({Impact.At,Impact.Normal,Impact.Body,FMath::Rand(),Time,Blood});
}
void FRailSession::DrawMark(const FMark& M)
{
    FVector P=M.At,N=M.Normal;
    if(M.Id>=0){
        const auto* Body=Bodies.FindByPredicate([&](const FSurfaceRange& B){return B.Id==M.Id;});
        if(!Body)return;
        P=Body->At+Body->Rot.RotateVector(P);
        N=Body->Rot.RotateVector(N);
    }
    if(FVector::DistSquared(P,Eye)>90*90)return;
    FRandomStream RNG(M.Seed);
    FVector U=(N^(FMath::Abs(N.Z)>.91f?FVector::ForwardVector:FVector::UpVector)).GetSafeNormal();
    FVector V=N^U;
    P+=N*.004f-FVector(Origin,0,0);
    auto& L=Layers[0];
    auto Blob=[&](FVector Mid,float Rx,float Ry,FColor Color,float Jitter,int Count){
        FVector Prev=Mid+U*Rx;
        for(int J=1;J<=Count;J++){
            float A=J*(2*PI/Count);
            FVector Next=Mid+(U*(Rx*FMath::Cos(A))+V*(Ry*FMath::Sin(A)))*(J==Count?1.f:RNG.FRandRange(1-Jitter,1+Jitter));
            for(auto Pt:{Mid,Prev,Next})L.Vertex(Pt,N,Color,M.Blood?16:15);
            Prev=Next;
        }
    };
    if(!M.Blood){
        Blob(P,.052f,.047f,FColor(125,105,82),.32f,13);
        Blob(P+N*.001f,.033f,.031f,FColor(26,20,17),.16f,12);
        Blob(P+N*.002f,.021f,.02f,FColor(6,5,4),.09f,10);
    }else{
        Blob(P,.19f,.15f,FColor(113,12,8),.44f,24);
        Blob(P+N*.001f,.11f,.085f,FColor(74,5,4),.37f,17);
        for(int I=0;I<19;I++){
            float A=RNG.FRandRange(0,2*PI);
            float S=RNG.FRandRange(.006f,.029f);
            FVector Spot=P+(U*FMath::Cos(A)+V*FMath::Sin(A))*RNG.FRandRange(.16f,.41f);
            Blob(Spot+N*(.0001f*I),S,S*1.28f,FColor(121,13,9),.43f,7);
        }
        if(FMath::Abs(N.Z)<.4f)for(int I=0;I<3;I++){
            float Len=RNG.FRandRange(.04f,.19f)*FMath::Min(1.f,(Time-M.Born)*.36f);
            Blob(P+U*((I-1)*.063f)+V*(Len+.052f)+N*.0013f,.009f,Len+.012f,FColor(98,8,6),.14f,12);
        }
    }
}
