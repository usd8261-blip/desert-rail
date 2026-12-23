#include "RailSession.h"
#include "RailMode.h"
#include "PackedNormal.h"

namespace {
float Ease(float V,float A,float B){return FMath::SmoothStep(A,B,V);}
float Zone(float D){return FMath::Fmod(D+2280,2280.f);}
float Wave(float D){return FMath::Sin(D);}
}
float FRailSession::Rail(float D,bool Other)const
{
    if(D<225)return 0;
    int32 K=FMath::FloorToInt((D-225)/2280);
    float S=D-225-K*2280;
    bool Left=K>0 && (Run.Left.Contains(K)!=Other);
    if(Left)return -(31*Ease(S,0,95)+17*Ease(S,32,225))*(1-Ease(S,260,520));
    return (43*Ease(S,0,114)+23*Ease(S,52,242))*(1-Ease(S,312,520));
}
float FRailSession::Heading(float D)const{return FMath::RadiansToDegrees(FMath::Atan(Rail(D+.5f)-Rail(D-.5f)));}
float FRailSession::Night()const{return Ease(Run.Clock,77,97)*(1-Ease(Run.Clock,143,159));}
void FRailLayer::Vertex(FVector V,FVector N,FColor Color,int32 Tag)
{
    P.Add(V*100);
    FVector U=FMath::Abs(N.Z)>.999f?FVector::ForwardVector:FVector(-N.Y,N.X,0).GetSafeNormal();
    FPackedNormal Pair[2]={FPackedNormal(U),FPackedNormal(FVector4(N,1))};
    uint64 Both;
    FMemory::Memcpy(&Both,Pair,8);
    B.Add(Both);C.Add(Color);T.Add(FVector2D(Tag,0));
}
void FRailSession::Model(const FString& Id,FVector At,FRotator R,FVector Scale,int32 Paint)
{
    auto* Data=Models.Find(Id);
    if(!Data)return;
    FQuat Q=R.Quaternion();
    At.X-=Origin;
    for(const auto& V:*Data)
    {
        int Tag=V.Tag;
        auto& L=Layers[Tag==3?1:Tag==6||Tag==8?2:Tag==5?3:0];
        FColor C(V.R,V.G,V.B);
        if(Paint && Tag==-3 && V.G>V.R+12 && V.G<145)
        {
            if(Paint==1)Swap(C.R,C.G);
            if(Paint==2)Swap(C.G,C.B);
            if(Paint==3)C=FColor(162,110,45);
        }
#if PLATFORM_ANDROID
        // Mobile uses baked vertex tints instead of extra fragment noise.
        if(Tag<=-10&&Run.Mud>.001f){
            const float Splatter=.12f*Wave(V.Pos.X*18+V.Pos.Z*31);
            const float T=FMath::Clamp(Run.Mud*(.99f-.18f*V.Pos.Z+Splatter),0.f,.85f);
            C=FColor(uint8(FMath::Lerp(float(C.R),114.f,T)),uint8(FMath::Lerp(float(C.G),77.f,T)),uint8(FMath::Lerp(float(C.B),49.f,T)));
        }
#endif
        FVector P=At+Q.RotateVector(V.Pos*Scale);
        FVector N=Q.RotateVector(FVector(V.NX,V.NY,V.NZ)/127);
        if(((Eye-FVector(Origin,0,0)-P)|N)<0)N=-N;
        // Encode two model-space coordinates alongside the integer surface ID.
        // On a moving car neither grain nor fabric should slide over the mesh.
        if(Tag==-3)Tag=-14;
        L.Vertex(P,N,C,Tag);
        if(FMath::Abs(Tag)>=10 && FMath::Abs(Tag)<=14){
            const auto& W=V.Pos;
            const float X=FMath::Abs(V.NX),Y=FMath::Abs(V.NY),Z=FMath::Abs(V.NZ);
            const bool Top=Z>=X&&Z>=Y;
            const float U=Top||Y>=X?W.X:W.Y;
            L.T.Last()=FVector2D(Tag+U/256.f,Top?W.Y:W.Z);
        }
    }
}
void FRailSession::Face(FVector A,FVector B,FVector C,FVector D,FColor Color,int Tag)
{
    FVector N=((B-A)^(C-A)).GetSafeNormal();
    for(FVector V:{A,B,C,A,C,D})Layers[Tag==5?3:0].Vertex(V-FVector(Origin,0,0),N,Color,Tag);
}
void FRailSession::Box(FVector BasePos,FVector Size,FColor C,int Tag)
{
    FVector X(Size.X,0,0),Y(0,Size.Y,0),Z(0,0,Size.Z);
    FVector A=BasePos-(X+Y)*.5f,B=A+X,D=A+Y,E=B+Y;
    Face(A,D,E,B,C,Tag);Face(A+Z,B+Z,E+Z,D+Z,C,Tag);
    Face(A,B,B+Z,A+Z,C,Tag);Face(B,E,E+Z,B+Z,C,Tag);
    Face(E,D,D+Z,E+Z,C,Tag);Face(D,A,A+Z,D+Z,C,Tag);
}
void FRailSession::Track(float D,bool Other)
{
    float A=Rail(D-2,Other),B=Rail(D+2,Other);
    if(Other && FMath::Abs(Rail(D)-Rail(D,true))<.2f)return;
    Model(FMath::Abs(D-Eye.X)<68?TEXT("rail"):TEXT("far"),{D,(A+B)*.5f,Other?.01f:0.f},
        FRotator(0,FMath::RadiansToDegrees(FMath::Atan2(B-A,4)),0),{FMath::Sqrt(1+(B-A)*(B-A)/16),1,1});
}
void FRailSession::TrainModel(float D,FRailCar* Car)
{
    FVector A(D,Rail(D),0);
    FRotator R(0,Heading(D),Car?Speed*.025f*Wave(Time*4+D):0);
    const int First=Layers[0].P.Num();
    if(!Car)
    {
        Model(Run.Motor==1?TEXT("diesel"):Run.Motor==2?TEXT("electric"):TEXT("engine"),A,R,FVector::OneVector,Run.Paint);
        int Phase=int(FMath::Fmod(D/(.92f*2*PI),1.f)*24)%24;
        if(!Run.Motor)Model(FString::Printf(TEXT("gear%d"),Phase),A,R);
        if(!Run.Cars.Num())Model(TEXT("steps"),A,R);
        float Power=Run.Motor?0.f:Speed/24;
        Bodies.Add({First,Layers[0].P.Num(),0,A,R.Quaternion()});
        for(int Sign:{-1,1})for(int I=0;I<5;I++){
            float T=FMath::Fmod(Time*1.8f+I*.2f,1.f);
            float Radius=.16f*Power*(1-T);
            if(Radius>.008f)Model(TEXT("steam"),A+R.RotateVector({4.08f-T*Power*3,Sign*(1.97f+T*.87f),.67f+T*.69f}),R,{Radius,Radius*1.28f,Radius});
        }
        return;
    }
    bool Closed=Car->Closed&&Car->HasDoors();
    Model(FString::Printf(TEXT("%s%d"),Closed?TEXT("closed"):TEXT("car"),Car->Kind),A,R,FVector::OneVector,Car->Paint);
    if(!Car->VisualId)Car->VisualId=NextBody++;
    Bodies.Add({First,Layers[0].P.Num(),Car->VisualId,A,R.Quaternion()});
    if(Car->Covered())Pendants(A,R,Car->Parked<0);
    if(Car->Prop>=0)Model(FString::Printf(TEXT("prop%d"),Car->Prop),A+R.RotateVector(Car->Place+FVector(0,0,Deck)),R+Car->Rotation);
    if(Car->Kind==6&&Car->Crop>=0)Model(FString::Printf(TEXT("garden%d"),FMath::Clamp(int(Car->Crop/12),0,5)),A+FVector(0,0,Deck-1.11f),R);
}
void FRailSession::Landscape()
{
    Sites.Reset();
    const float Landmarks[]={144,1040,1440,1696,1960,2424,3320};
    float D=Aboard?Run.Train:Player.X;
    int Range=Options[0]+54;
    for(int K=FMath::Max(0,FMath::FloorToInt((D-Range)/105));K*105<D+Range;K++)
    {
        float X=K*105.f+55;
        float Z=Zone(X);
        if((Z>760 && Z<995)||(Z>1138 && Z<1254)||FMath::Abs(X-Village)<50)continue;
        FRandomStream Gen(K*313+Run.Seed);
        float Y=Rail(X)+(K%2?-1:1)*Gen.FRandRange(13,23);
        if(Y>0)for(float Mark:Landmarks){
            if(FMath::Abs(FMath::Fmod(X,4560.f)-Mark)<(Mark==144?79:42)){
                Y=Rail(X)-(Y-Rail(X));
                break;
            }
        }
        Sites.Add({K,K%8==1?1:K%8==3?3:0,{X,Y,0}});
    }
    for(int K=FMath::Max(0,FMath::FloorToInt((D-Range)/4560));K*4560<D+Range;K++)
        for(int J=0;J<7;J++){
            float X=4560*K+Landmarks[J];
            if(FMath::Abs(X-D)<Range+60)Sites.Add({-10-K*7-J,10+J,{X,0,0}});
        }
    float V=Rail(Village)+24;
    if(FMath::Abs(D-Village)<Range){
        int J=0;
        for(auto P:{FVector(-15,-10,0),FVector(-12,1,0),FVector(-9,12,0),FVector(10,-11,0),FVector(14,9,0)})
            Sites.Add({-1-J++,0,P+FVector(Village,V,0)});
    }
}
void FRailSession::World(FRailFrame& F)
{
    int Range=Options[0];
    int First=FMath::FloorToInt((Eye.X-Range)/4);
    int Lights=0;
    for(int I=First;I*4<Eye.X+Range;I++){
        float D=I*4.f;
        Track(D,false);
        if(D>2280)Track(D,true);
        if(I%2)continue;
        float U=Zone(D);
        if((D>=0&&FMath::Abs(U-1196)<51)||FMath::Abs(D-Village)<28)continue;
        bool Forest=U>455&&U<885,Marsh=U>1370&&U<1810,Snow=U>1820&&D>0;
        for(int Sign:{-1,1}){
            FRandomStream G(uint32(I)*113u+uint32(Run.Seed)+(Sign>0?317u:0u));
            for(int Band=0;Band<4;Band++){
                float P=D+G.FRandRange(-3,3);
                float Y=Rail(P)+Sign*(9+Band*28+G.FRandRange(0,23));
                if(FMath::Abs(Y-Rail(P,true))<8||FMath::Abs(Y-Rail(P))<8||
                   (U>778&&U<960&&FMath::Abs(Y)<27)||
                   (FMath::Abs(Y+22)<16&&(FMath::Abs(U-967)<16||FMath::Abs(U-2140)<16)))continue;
                if(Sites.ContainsByPredicate([&](const FRailSite& S){
                    if(S.Kind>=10)return Y>6&&Y<129&&FMath::Abs(P-S.At.X)<(S.Kind==10?76:38);
                    return FMath::Abs(P-S.At.X)<6&&FMath::Abs(Y-S.At.Y)<6;
                }))continue;
                float H=Ground(P,Y);
                if(FMath::Abs(Ground(P,Y+1)-H)>1.1f)continue;
                float Chance=G.GetFraction();
                if((Forest||Marsh||Snow)&&Chance<(Forest?.88f:Marsh?.58f:.44f)&&FMath::Abs(P-Eye.X)<165){
                    Model(Forest?TEXT("tree1"):Marsh?TEXT("tree3"):TEXT("tree4"),{P,Y,H},FRotator(0,P,0),FVector(G.FRandRange(.6f,1.5f)));
                }else if(!Forest&&!Marsh&&!Snow&&Chance<.16f){
                    Model(TEXT("cactus"),{P,Y,H-.06f},FRotator(0,P,0),FVector(G.FRandRange(.45f,1.45f)));
                }else if(Chance>.82f){
                    float R=G.FRandRange(.22f,1.15f);
                    FVector Top(P,Y,H+R*.61f),Prev(P+R,Y,H-R*.44f);
                    for(int S=1;S<=6;S++){
                        float A=S*PI/3;
                        FVector Next(P+R*FMath::Cos(A),Y+.78f*R*Wave(A),H-R*.44f);
                        Face(Prev,Next,Top+(Next-Top)*.18f,Top,FColor(134,93,65),-2);
                        Prev=Next;
                    }
                }
            }
        }
    }
    for(int I=FMath::Max(0,FMath::FloorToInt((Eye.X-Range)/2280));I*2280<Eye.X+Range;I++){
        float D=I*2280.f;
        if(FMath::Abs(D+871-Eye.X)<Range+80){
            Model(TEXT("tunnel"),{D+793,0,0});
            F.Tunnel={Base(D+793),Base(D+949),4.65f,float(Eye.X>D+793&&Eye.X<D+949&&FMath::Abs(Eye.Y)<4.65f)};
            if(I%4==2&&!Run.Fixed.Contains(I))Box({D+889,0,0},{1,3,1},FColor(94,71,55));
        }
        for(float Lake:{D+967,D+2140})if(FMath::Abs(Eye.X-Lake)<Range){
            Model(TEXT("lake"),{Lake,0,0});
            F.Lake={-22,Base(Lake),13,12};
            if(Lake>D+2000)Box({Lake,-22,.07f},{17,19,.03f},FColor(177,211,228));
        }
        if(FMath::Abs(Eye.X-D-1196)<Range+50)Model(TEXT("bridge"),{D+1196,0,0});
        if(FMath::Abs(Eye.X-D-64)<Range&&!Riding)Model(TEXT("horse"),{D+64,-7,0});
    }
    if(FMath::Abs(Eye.X-144)<Range)Model(TEXT("auto"),{144,22,0});
    for(int K=FMath::Max(0,int((Eye.X-Range)/4560));K*4560<Eye.X+Range;K++){
        float D=K*4560.f;
        if(FMath::Abs(Eye.X-D-2230)<Range)Model(TEXT("haven"),{D+2230,0,0});
        if(FMath::Abs(Eye.X-D-1040)<Range)Model(TEXT("traveler"),{D+1040,31,0});
    }
    for(int K=FMath::Max(0,int((Eye.X-Range)/2280));K*2280<Eye.X+Range;K++){
        float D=K*2280.f;
        if(FMath::Abs(Eye.X-D-404)<Range)Model(TEXT("depot"),{D+404,(K?89.f:Rail(404)-11.5f),0});
        if(FMath::Abs(Eye.X-D-735)<115)for(int J=0;J<3;J++)
            Model(TEXT("deer"),{D+735+5*Wave((Time+J)*.4f),10+J*2+4*Wave((Time+J)*.55f),0});
    }
    if(FMath::Abs(Eye.X-Village)<Range)Model(TEXT("school"),{Village,Rail(Village)+24,0});
    for(auto& S:Sites){
        if(FMath::Abs(Eye.X-S.At.X)>Range+(S.Kind==10?76:40))continue;
        bool Big=S.Kind>=10;
        int Style=S.Architecture();
        const TCHAR* Prefix=Style>=20?TEXT("cottage"):Big?TEXT("site"):TEXT("house");
        int StartFace=Layers[0].P.Num();
        if(Run.Ruins.Contains(S.Id))Collapse(S);
        else Model(FString::Printf(TEXT("%s%d"),Prefix,Style>=20?Style-19:Style%10),S.At,FRotator(0,S.At.Y<0?180:0,0));
        if(!S.Kind&&S.Id>=0&&!Run.Ruins.Contains(S.Id))
            Bodies.Add({StartFace,Layers[0].P.Num(),-2-S.Id,S.At,FQuat::Identity});
        if(S.Kind==16){
            for(int Side:{-1,1})for(int I=0;I<19;I++){
                float T=FMath::Fmod(Time*.14f+I/19.f+(Side>0?.37f:0.f),1.f);
                float Radius=(1.68f+T*5.2f)*FMath::Sqrt(1-T);
                FVector Puff(15*Side+T*T*15+Wave(17*T+Side),49+T*Wave(23*T),14+T*22);
                Model(TEXT("smoke"),S.At+Puff,FRotator(0,360*T,0),FVector(Radius));
            }
        }
        if(!Big && !S.Kind && !Run.Ruins.Contains(S.Id) && Lights<3)F.Houses[Lights++]={S.At.Y,Base(S.At.X),1,0};
        if(S.Kind!=1&&!Run.Loot.Contains(S.Id)){
            FVector P=S.LootPoint()+FVector(0,0,.08f);
            Model(TEXT("chest"),P);
        }
    }
    TrainModel(Run.Train,nullptr);
    for(int J=0;J<Run.Cars.Num();J++){
        float D=Centre(J);
        TrainModel(D,&Run.Cars[J]);
        float Front=J?Centre(J-1):Run.Train;
        FVector A=OnTrain(D,4.72f,0,0);
        FVector B=OnTrain(Front,J?-4.72f:-5.82f,0,0);
        Model(J?TEXT("gang1"):TEXT("gang0"),(A+B)*.5f,(B-A).Rotation(),{(B-A).Size(),1,1});
    }
    for(auto& C:Run.Park)if(FMath::Abs(C.Parked-Eye.X)<Range)TrainModel(C.Parked,&C);
    SolidEnd=Layers[0].P.Num();
    DrawEffects(F);
    Peers();
    for(auto& Z:Enemies)Model(FString::Printf(TEXT("walker%d"),int(Time*6)%4),Z.At,FRotator(0,(Player-Z.At).Rotation().Yaw,0));
    if(!Aboard && Cut<=0 && Page==2){
        if(Riding)Model(TEXT("horse"),Player,FRotator(0,Yaw,0));
        Model(TEXT("hand"),Eye,Camera);
    }
}
void FRailSession::Scene(FRailFrame& F)
{
    for(auto& L:Layers)L.Clear();
    Bodies.Reset();BulbPositions.Reset();SolidEnd=0;
    Origin=FMath::FloorToInt(Run.Train/2280)*2280;
    float D=Run.Train,Y=Rail(D),U=Zone(D);
    FVector Train(D,Y,0);
    Camera=FRotator(Pitch,Yaw+(Aboard?Heading(D):0),0);
    bool Studio=Panel==1||Page==5||Page==6;
    if(Page==5||Page==6){
        Eye={float(Origin)-14.85f,0,5.25f};
        Camera=FRotator(-11,0,0);
        const float Height[]={.92f,1.82f,1.72f,1.82f,2.1f,2.1f,2.1f,1.52f,2.1f};
        const float Zoom[]={3.75f,2.43f,4.9f,5.6f};
        float Scale=Page==5?1.f:Zoom[Row]*1.19f;
        Model(FString::Printf(TEXT("%s%d"),Page==5?TEXT("car"):TEXT("prop"),Row),
            {float(Origin),5.44f,Page==5?2.37f-Height[Row]*1.18f:2.37f},
            FRotator(0,(Page==5?72.f:38.f)+9*Wave(Time*.59f),0),FVector(Scale));
    }else if(Studio){
        Eye={float(Origin)-2.85f,0,2};Camera=FRotator::ZeroRotator;
        Model(FString::Printf(TEXT("item%d"),Order[Item]),{float(Origin),.65f,2},FRotator(0,Angle,0));
    }else{
        if(Page<=1){
            float A=Page==1?1+Intro*.13f:1.04f+.13f*Wave(Time*.11f);
            Eye=Train+FVector(18*FMath::Cos(A),18*Wave(A),5.45f);
            Camera=(Train+FVector(0,0,2.52f)-Eye).Rotation();
            if(Page==0)Camera.Yaw-=18;
        }else if(Cut>0){
            FVector P(Village,Rail(Village)+24,1);
            Eye=P+FVector(11-Cut*4,-17-Cut,7+Cut);
            Camera=(P-Eye).Rotation();
        }else if(!Aboard)Eye=Player+FVector(0,0,Riding?2.55f:1.68f);
        else if(Cab)Eye=Train+FRotator(0,Heading(D),0).RotateVector({-3.98f,1.51f,3.47f});
        else{
            Eye=Train+FVector(0,0,3.82f)-Camera.Vector()*(U>778&&U<964?9.f:20.f);
            Eye.Z=FMath::Max(.65f,Eye.Z);
            if(U>778&&U<964){
                // Keep the chase camera between the carriage roof and the arched ceiling.
                Eye.Y=FMath::Clamp(Eye.Y,-3.6f,3.6f);
                const float Side=FMath::Clamp((FMath::Abs(Eye.Y)-2.4f)/1.2f,0.f,1.f);
                Eye.Z=FMath::Lerp(5.58f,FMath::Min(4.35f,Eye.Z),Side);
            }
        }
        if(Aboard||Page<2||Cut>0)Eye.Z=FMath::Max(Eye.Z,Ground(Eye.X,Eye.Y)+.85f);
        World(F);
    }
    auto& L=Layers[0];
    F.End[0]=L.P.Num();
    for(int I=1;I<4;I++){
        L.P.Append(Layers[I].P);L.B.Append(Layers[I].B);L.C.Append(Layers[I].C);L.T.Append(Layers[I].T);F.End[I]=L.P.Num();
    }
    F.Position=L.P.GetData();F.Basis=L.B.GetData();F.Colors=L.C.GetData();F.UV=L.T.GetData();
    F.Eye={Base(Eye.X)*100,Eye.Y*100,Eye.Z*100,Studio?75.f:float(Options[6])};
    F.Look={Camera.Pitch,Camera.Yaw,Speed,Run.Fuel};
    F.Train={Y,Base(D),FMath::DegreesToRadians(Heading(D)),Run.Mud};
    float Rain=Ease(Run.Weather,24,31)*(1-Ease(Run.Weather,46,54));
    float Snow=U>1820?.4f+Rain*.6f:0;
    F.Weather={Night(),Snow>0||U<455?0.f:Rain,Snow,U<455?Rain:0};
    F.Clock={Time,Run.Clock,1-Ease(Run.Clock,0,11),Rain*FMath::Pow(FMath::Max(0.f,Wave(Time*2)),100.f)};
    const float Wet=U>=455&&U<=1820&&!Studio&&F.Tunnel.W<.5f?
        Ease(Run.Weather,25,36)*(1-Ease(Run.Weather,52,80)):0.f;
    F.World={0,float(Options[0]),Wet,float(Origin%65536)};
    const bool Flood=!Studio && Sites.ContainsByPredicate([&](const FRailSite& S){
        return S.Kind==13 && FMath::Abs(Eye.X-S.At.X)<102 && Eye.Y>-48 && Eye.Y<130;
    });
    F.Light={Y,Base(D),Has(3)&&Run.Lights?1.f:0.f,Flash*10};
    F.Grading={1,1,1,0};
    F.Story={D,0,float(Run.Stage),Run.Health};
    bool Bits[]={Page!=2||Panel!=0||CrewMenu!=0||Down,Options[1]!=0,Options[2]!=0,Cab&&Aboard&&Page==2&&!Studio,Options[3]!=0,Options[4]!=0,true,Options[5]!=0,true,true,false,Run.Lights&&Run.Battery>0,Lamp,Run.Day%4==0,Aboard,Cab,Inside(),Studio,Eye.Z<0,Flood};
    for(int I=0;I<UE_ARRAY_COUNT(Bits);I++)if(Bits[I])F.Flags|=1u<<I;
    F.Page=Page;F.Panel=Panel;F.Wagons=Run.Cars.Num();
}
