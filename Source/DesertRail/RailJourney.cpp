#include "RailSession.h"
#include "RailMode.h"
#include "RailArchitecture.h"
#include "Components/AudioComponent.h"

namespace {
float Cycle(float D){return FMath::Fmod(D+2280,2280.f);}
float Gap(FVector A,FVector B){return FVector::Dist2D(A,B);}
}
void FRailSession::Say(FString Text,float Seconds){Message=MoveTemp(Text);MessageTime=Seconds;}
bool FRailSession::Has(int32 Kind)const{return Run.Cars.ContainsByPredicate([Kind](const FRailCar& C){return C.Kind==Kind;});}
int32 FRailSession::CarAt()const
{
    if(Aboard||FMath::Abs(Player.Y-Rail(Player.X))>2.3f)return -1;
    int Index=FMath::RoundToInt((Centre(0)-Player.X)/8.15f);
    return Run.Cars.IsValidIndex(Index)&&FMath::Abs(Centre(Index)-Player.X)<3.6f?Index:-1;
}
bool FRailSite::Contains(FVector Point,bool Shelter)const
{
    FVector Local=Point-At;
    if(At.Y<0)Local=-Local;
    if(FMath::Abs(Local.X)>(Kind>=10?76.f:6.f))return false;
    const float Pad=Shelter?0.f:.21f;
    for(const auto& Area:BuildingAreas(Architecture())){
        if(Area.Shelter!=Shelter)continue;
        if(Local.X>Area.Left-Pad&&Local.X<Area.Right+Pad&&
           Local.Y>Area.Front-Pad&&Local.Y<Area.Back+Pad)return true;
    }
    return false;
}
bool FRailSession::Inside()const
{
    if(Aboard)return true;
    int C=CarAt();
    if(C>=0&&Player.Z<3&&Run.Cars[C].Kind>=4)return true;
    for(auto& S:Sites)if(S.Contains(Player,true))return true;
    FVector P=Player-FVector(Village,Rail(Village)+24,0);
    return P.Y>6&&P.Y<16&&P.X>-4&&P.X<8;
}
bool FRailSession::Clear(FVector At)const
{
    float X=At.X-Run.Train,Y=FMath::Abs(At.Y-Rail(At.X));
    if(X>-1.2f&&X<4.2f&&Y<1.6f&&At.Z<4)return false;
    if(Cycle(At.X)>793&&Cycle(At.X)<949&&FMath::Abs(At.Y)>4.35f&&FMath::Abs(At.Y)<12)return false;
    if(FMath::Abs(Cycle(At.X)-1196)<48&&FMath::Abs(At.Y)>4.85f)return false;
    if(Y<2.1f&&Y>1.47f&&At.Z<3.8f){
        for(int I=0;I<Run.Cars.Num();I++){
            float L=FMath::Abs(At.X-Centre(I));
            if(L<3.43f&&Run.Cars[I].Kind>=4&&(L>.77f||Run.Cars[I].Closed||At.Y<Rail(At.X)))return false;
        }
    }
    for(auto& S:Sites)if(S.Contains(At,false))return false;
    FVector V=At-FVector(Village,Rail(Village)+24,0);
    if(V.Y>5.8f&&V.Y<16.2f&&V.X>-4.2f&&V.X<8.2f){
        if(V.Y>15.8f||V.X<-3.8f||V.X>7.8f)return false;
        if(V.Y<6.2f&&FMath::Abs(V.X-4)>.9f)return false;
        if(FMath::Abs(V.X-2)<.18f&&FMath::Abs(V.Y-8)>.9f)return false;
    }
    return true;
}
void FRailSession::Interact(bool Do)
{
    Hint.Reset();
    if(Aboard){
        if(Guest&&Speed>1){Hint=TEXT("Дождись остановки");return;}
        Hint=TEXT("Выйти из кабины");
        if(Do){
            Aboard=false;Cab=false;if(!Guest)Speed=0;Pitch=-6;
            Player={Run.Train-2.4f,Rail(Run.Train-2.4f)+3.1f,0};Yaw=-90;
        }
        return;
    }
    if(Riding){Hint=TEXT("Спешиться");if(Do)Riding=false;return;}
    FVector V(Village,Rail(Village)+24,0);
    FVector P=Player-V;
    if(Gap(Player,V+FVector(-1,0,0))<2.4f){
        Hint=TEXT("Включить диктофон Лиды");
        if(Do){Run.Stage=3;Audio(TEXT("last-signal"));Note=16.5f;Say(TEXT("Коля, Мишка со мной. Коленки ободрал, а так целый."),6);}
        return;
    }
    if(Gap(Player,V-FVector(0,6,0))<1.8f){
        Hint=TEXT("Осмотреть детскую куртку");
        if(Do){Audio(TEXT("kolya-jacket"));Say(TEXT("Чуть сердце не встало… У Мишки на локте заплатка. А тут нет."),6);}
        return;
    }
    const FVector Clues[]={{3.6f,-2,0},{-2,2.6f,0},{5.25f,-5.8f,0},{5,15.65f,0},{6.6f,12.65f,0},{3.45f,9.97f,0}};
    const TCHAR* Lines[]={TEXT("В колесе застрял край одеяла."),TEXT("Документы, ключи, мелочь… Даже сумки застегнуть не успели."),TEXT("Ключ в замке. Дверь так и осталась открытой."),TEXT("Воду брать у дежурного. Детей без взрослых не выпускать."),TEXT("Вместо подушки свернули свитер. А рядом ещё одна постель, детская."),TEXT("Все упаковки пустые. В бутылке на дне ещё осталось немного воды.")};
    for(int I=0;I<6;I++)if(Gap(P,Clues[I])<1.6f){Hint=TEXT("Осмотреть");if(Do)Say(Lines[I],5);return;}
    float U=Cycle(Player.X);
    if(FMath::Abs(U-64)<2.5f&&FMath::Abs(Player.Y+7)<2.5f){Hint=TEXT("Сесть на лошадь");if(Do)Riding=true;return;}
    if(FMath::Square((U-967)/14.f)+FMath::Square((Player.Y+22)/15)<1||
       FMath::Square((U-2140)/14.f)+FMath::Square((Player.Y+22)/15)<1){
        Hint=TEXT("Набрать воды");
        if(Do){Run.Stock[1]+=3;Say(TEXT("Вода +3"));}
        return;
    }
    int Sector=FMath::FloorToInt(Player.X/2280);
    if(FMath::Abs(U-889)<4&&Sector%4==2&&!Run.Fixed.Contains(Sector)){
        Hint=TEXT("Расчистить путь");if(Do){Run.Fixed.Add(Sector);Run.Stock[2]+=3;}return;
    }
    for(auto& S:Sites){
        if(FVector::Dist(Player,S.LootPoint())>(S.Kind==1?3.f:2.25f))continue;
        if(S.Kind==1){Hint=TEXT("Набрать воды из башни");if(Do)Run.Stock[1]+=4;return;}
        if(Run.Loot.Contains(S.Id)){Hint=TEXT("Ящик пуст");return;}
        Hint=TEXT("Забрать припасы");
        if(Do){
            if(Guest)Owner->RequestAction(0,S.Id);else Supplies(S.Id);
        }
        return;
    }
    float Side=Player.Y-Rail(Player.X);
    if(Guest&&GapToTrain()<5){Hint=TEXT("Сесть в поезд");if(Do)Aboard=true;return;}
    if(FMath::Abs(Player.X-Run.Train+2.55f)<2.5f&&FMath::Abs(Side)<3.7f){
        if(Side<-.3f){Hint=TEXT("Верстак  /  собрать вагон");if(Do)Menu(5);}
        else if(Player.Z<1){Hint=TEXT("Подняться в кабину");if(Do){Player.Y=Rail(Player.X)+1;Player.Z=1.11f;}}
        else {Hint=TEXT("Занять место машиниста");if(Do){Aboard=true;Cab=true;Pitch=0;Yaw=0;}}
        return;
    }
    for(int J=0;J<Run.Cars.Num();J++)if(FMath::Abs(Player.X-Centre(J))<3.6f&&FMath::Abs(Side)<4){
        auto& C=Run.Cars[J];
        if(FMath::Abs(Side)>2||Player.Z<1){
            Hint=C.Closed?TEXT("Открыть дверь"):TEXT("Подняться в вагон");
            if(Do){if(C.Closed)C.Closed=false;else Player={Centre(J),Rail(Centre(J)),1.11f};}
        }else if(C.Kind==4){
            Hint=TEXT("Отдохнуть до утра");
            if(Do){Run.Clock=0;Run.Day++;Run.Health=100;Enemies.Reset();Say(TEXT("Рассвет. Здоровье восстановлено."));}
        }else if(C.Kind==6){
            Hint=C.Crop<0?TEXT("Посадить за 1 воду"):C.Crop<60?TEXT("Проверить урожай"):TEXT("Собрать урожай");
            if(Do){
                if(C.Crop>=60){Run.Stock[0]+=3;C.Crop=-1;Say(TEXT("Еда +3"));}
                else if(C.Crop>=0)Say(FString::Printf(TEXT("До урожая %d с"),int(60-C.Crop)));
                else if(Run.Stock[1]>0){Run.Stock[1]--;C.Crop=0;}else Say(TEXT("Нужна вода"));
            }
        }else if(C.Kind==1){
            Hint=TEXT("Взять воду из цистерны");if(Do&&Run.Storage[2]){Run.Storage[2]--;Run.Stock[1]++;}
        }else if(C.Kind==5){
            Hint=TEXT("Склад  /  переместить материалы");if(Do)Menu(10);
        }else if(C.Kind==2){
            Hint=TEXT("Улучшить двигатель за 5 металла");
            if(Do&&Run.Stock[3]>=5&&Run.Upgrade<4){Run.Upgrade++;Run.Stock[3]-=5;Say(TEXT("Увеличена мощность двигателя"));}
        }else{Hint=TEXT("Мебель");if(Do)Menu(6);}
        return;
    }
    if(FMath::Abs(Player.X-Run.Train)<6&&FMath::Abs(Side)<5){
        Hint=TEXT("Обслуживание поезда");if(Do)Menu(7);
    }
}
void FRailSession::Supplies(int32 Id)
{
            Run.Loot.Add(Id);
            FRandomStream G(Run.Seed+Id);
            int Wood=G.RandRange(3,8),Metal=G.RandRange(4,9);
            Run.Stock[2]+=Wood;Run.Stock[3]+=Metal;Run.Stock[4]++;Run.Stock[5]+=G.RandRange(2,7);
            Run.Stock[0]+=G.RandRange(1,3);Run.Stock[1]+=G.RandRange(1,3);Run.Stock[6]+=G.RandRange(0,1);
            Say(FString::Printf(TEXT("Доски +%d   Металл +%d   Канистра +1   Еда, вода и патроны"),Wood,Metal));
}
void FRailSession::Fire()
{
    if(Aboard||Flash>0||Run.Stock[5]<=0)return;
    --Run.Stock[5];Flash=.12f;Audio(TEXT("shot"),false);
    float Best=65;int Index=-1;
    for(int J=0;J<Enemies.Num();J++){
        FVector Delta=Enemies[J].At+FVector(0,0,1.3f)-Eye;
        float D=Delta|Camera.Vector();
        if(D>0&&D<Best&&(Delta-Camera.Vector()*D).Size()<.85f){Best=D;Index=J;}
    }
    if(Index>=0){if(Guest)Owner->RequestAction(1,Index);else Enemies.RemoveAtSwap(Index);}
}
void FRailSession::Encounter(float Dt)
{
    if(Guest)return;
    Spawn-=Dt;
    bool Horde=Run.Day%4==0;
    if(Night()>.6f&&Spawn<=0&&Enemies.Num()<(Horde?36:12)){
        Spawn=Horde?.8f:3.1f;
        float A=FMath::FRandRange(0,2*PI);
        Enemies.Add({Player+FVector(21*FMath::Cos(A),21*FMath::Sin(A),-Player.Z),0});
    }
    for(int I=Enemies.Num()-1;I>=0;--I){
        auto& Z=Enemies[I];
        float D=Gap(Player,Z.At);
        if(D>88){Enemies.RemoveAtSwap(I);continue;}
        float Rel=Z.At.X-Run.Train;
        float Side=Z.At.Y-Rail(Z.At.X);
        bool Near=Rel<4.5f&&Rel>(Run.Cars.Num()?Centre(Run.Cars.Num()-1)-Run.Train-3.6f:-4.6f)&&FMath::Abs(Side)<2.39f;
        if(Near&&Speed>6){Enemies.RemoveAtSwap(I);continue;}
        Z.Cool-=Dt;
        FVector Next=Z.At+(Player-Z.At).GetSafeNormal2D()*Dt*(Horde?2.3f:1.75f);
        if(D>1.05f&&Clear(Next)&&(!Near||FMath::Abs(Next.Y-Rail(Next.X))>=FMath::Abs(Side)))Z.At=Next;
        Z.At.Z=Ground(Z.At.X,Z.At.Y);
        if(Z.Cool>0)continue;
        if(!Aboard&&D<1.6f&&FMath::Abs(Player.Z-Z.At.Z)<1.4f&&!Inside()){
            Run.Health-=9;Z.Cool=1.3f;
            if(VoiceDelay<=0){Audio(TEXT("zombie-hit"));VoiceDelay=60;}
        }else if(Near){Run.Condition=FMath::Max(0.f,Run.Condition-1);Z.Cool=2;}
    }
}
void FRailSession::Simulate(const FRailInput& I,float Dt)
{
    Hint.Reset();Flash=FMath::Max(0.f,Flash-Dt);VoiceDelay-=Dt;
    if(Cut>0){Cut-=Dt;return;}
    if(Note>0){
        float Before=Note;Note-=Dt;
        if(Before>10.55f&&Note<=10.55f)Say(TEXT("Они ночью в школу влезли. Мы через кухню, в окно."),5.18f);
        if(Before>5.37f&&Note<=5.37f)Say(TEXT("Идём по шпалам на север. У ретранслятора я тебя вызову."),5.37f);
    }
    Run.Clock+=Dt;
    if(Run.Clock>=160){Run.Clock-=160;Run.Day++;}
    Run.Weather=FMath::Fmod(Run.Weather+Dt,97.f);
    Run.Food=FMath::Max(0.f,Run.Food-Dt*.25f);
    Run.Water=FMath::Max(0.f,Run.Water-Dt*((Run.Weather>28&&Run.Weather<52&&!Inside())?.79f:.36f));
    if(!Run.Food||!Run.Water)Run.Health-=Dt*2;
    Run.Battery=FMath::Clamp(Run.Battery+Dt*((Speed>1||Has(7))?1.f:Run.Lights?-.24f:0),0.f,100.f);
    if(Lamp){Run.Charge-=Dt*.55f;if(Run.Charge<=0){Lamp=false;Run.Charge=0;}}
    for(auto& Car:Run.Cars)if(Car.Crop>=0)Car.Crop=FMath::Min(60.f,Car.Crop+Dt);
    Yaw=FRotator::NormalizeAxis(Yaw+I.DX*.018f*Options[7]);
    Pitch=FMath::Clamp(Pitch-I.DY*.018f*Options[7],-78.f,78.f);
    auto Down=[&](int Key){return int(I.Held[Keys[Key]]);};
    if(Aboard&&Guest){Player={Run.Train,Rail(Run.Train),1.11f};}
    else if(Aboard){
        float Top=Run.Reverse?10.f:Run.Condition<20?9.f:30.f+Run.Upgrade*3;
        float Throttle=Down(0)&&Run.Fuel>0?13.f:-1.6f;
        Speed=FMath::Clamp(Speed+Dt*(Down(1)?-20.f:Throttle),0.f,Top);
        float Travel=Speed*Dt;
        float Target=FMath::Max(0.f,Run.Train+(Run.Reverse?-Travel:Travel));
        for(auto& C:Run.Park)if(Target-11.6f-Run.Cars.Num()*8.15f<C.Parked){Target=C.Parked+11.6f+Run.Cars.Num()*8.15f;Speed=0;}
        int K=int(Target/2280);
        if(K%4==2&&Cycle(Target)>882&&Cycle(Run.Train)<=882&&!Run.Fixed.Contains(K)){
            Speed=0;Target=Run.Train;Say(TEXT("Завал. Выйди из кабины и расчисти путь."));
        }
        Run.Train=Target;
        Run.Condition=FMath::Max(0.f,Run.Condition-Travel*.004f);
        Run.Fuel=FMath::Max(0.f,Run.Fuel-Travel*(Run.Condition<35?.032f:.014f));
        Player={Target,Rail(Target),1.11f};
        if(Run.Stage==0&&Target>=100){
            Run.Stage=1;Audio(TEXT("lida-radio"));Say(TEXT("Коль, у Северной тормозни. Я тебе на площади оставила…"),5);
        }
        if(Run.Stage==1&&Target>=Village-5&&Target<Village+7){
            Run.Stage=2;Speed=0;Cut=7;
            for(int J=0;J<3;J++)Enemies.Add({FVector(Village+6*J,Rail(Village)+13+J,0),0});
        }
        if(Speed>0&&Roll<=0&&!Radio){Roll=3.8f/Speed;TrainAudio();}
        Roll-=Dt;
    }else{
        FRotator R(0,Yaw,0);
        FVector Dir=R.RotateVector(FVector(Down(0)-Down(1),Down(3)-Down(2),0)).GetSafeNormal();
        FVector Step=Dir*Dt*(Riding?12.f:I.Held[Keys[RailKey::Sprint]]?7.f:4.5f);
        FVector X=Player+FVector(Step.X,0,0);if(Clear(X))Player=X;
        FVector Y=Player+FVector(0,Step.Y,0);if(Clear(Y))Player=Y;
        float Tail=Run.Cars.Num()?Centre(Run.Cars.Num()-1)-3.5f:Run.Train-4.6f;
        bool On=Player.X>Tail&&Player.X<Run.Train-1.1f&&FMath::Abs(Player.Y-Rail(Player.X))<1.94f;
        float Floor=On?1.11f:Ground(Player.X,Player.Y);
        if(On&&Player.Z>=4&&CarAt()>=0&&Run.Cars[CarAt()].Kind>=4)Floor=4.14f;
        Jump-=Dt*19;
        Player.Z+=Dt*Jump;
        if(Player.Z<=Floor){Player.Z=Floor;Jump=0;}
        if(!Run.School&&Gap(Player,{Village,Rail(Village)+6,0})<4){
            Run.School=true;Audio(TEXT("kolya-school"));Say(TEXT("Чья это кровь?.. Мишка, только бы не твоя."),5);
        }
    }
    Encounter(Dt);Interact(false);
    if(Run.Health<=0){Run.Health=0;Menu(11);}
}