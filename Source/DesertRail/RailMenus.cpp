#include "RailSession.h"
#include "RailMode.h"
#include "Components/AudioComponent.h"

namespace {
const TCHAR* Cars[]={TEXT("Платформа"),TEXT("Цистерна"),TEXT("Мастерская"),TEXT("Прожектор"),TEXT("Крытый вагон"),TEXT("Склад"),TEXT("Теплица"),TEXT("Энергоблок"),TEXT("Стол"),TEXT("Шкаф"),TEXT("Стул"),TEXT("Сундук")};
const int Costs[][2]={{4,6},{5,8},{7,9},{4,10},{8,8},{9,7},{7,6},{6,12},{3,1},{5,2},{2,0},{3,2}};
const TCHAR* Controls[]={TEXT("Вперёд / тяга"),TEXT("Назад / тормоз"),TEXT("Влево"),TEXT("Вправо"),TEXT("Действие"),TEXT("Прыжок"),TEXT("Камера"),TEXT("Рюкзак"),TEXT("Фонарь"),TEXT("Радио"),TEXT("Реверс"),TEXT("Верстак")};
}
FString FRailSession::KeyCap(int K){
    if(K==32)return TEXT("Пробел");
    if(K==16)return TEXT("Shift");
    if(K==17)return TEXT("Ctrl");
    if(K>=48&&K<=90)return FString::Chr(K);
    return FString::Printf(TEXT("VK %d"),K);
}
void FRailSession::Menu(int32 Next)
{
    if((Next==4&&Page!=12)||(Next==9&&Page!=13))ReturnPage=Page;
    Page=Next;Row=0;Panel=0;Hover=-1;Remap=-1;
    if(Page==0||Page==8||Page==9)Refresh();
}
void FRailSession::Start(bool Resume)
{
    FRailRun Next;
    if(Resume&&!Load(Slot,Next)){Say(TEXT("В этом слоте нет сохранения"));return;}
    if(!Resume)Next.Seed=FMath::RandRange(1,65535);
    Run=MoveTemp(Next);
    Aboard=true;Riding=Cab=Lamp=Radio=false;Speed=Yaw=Intro=Cut=MessageTime=Note=Jump=0;Pitch=-12;
    Player={Run.Train,Rail(Run.Train),1.11f};
    Enemies.Reset();Menu(Resume?2:1);Landscape();
}
int32 FRailSession::Rows()const
{
    const int Sizes[]={5,0,0,6,11,8,4,8,5,5,4,2,12,2,2,1};
    return Sizes[Page];
}
FString FRailSession::Label(int32 N)const
{
    switch(Page){
    case 0:{
        const TCHAR* Lines[]={TEXT("Новый рейс"),TEXT("Загрузить рейс"),TEXT("Настройки"),TEXT("Управление"),TEXT("Выйти")};return Lines[N];}
    case 3:{
        const TCHAR* Lines[]={TEXT("Продолжить"),TEXT("Сохранить как…"),TEXT("Настройки"),TEXT("Управление"),TEXT("Главное меню"),TEXT("Выйти")};return Lines[N];}
    case 4:{
        const TCHAR* Lines[]={TEXT("Дальность, м"),TEXT("Тени"),TEXT("Детали поверхностей"),TEXT("Отражения"),TEXT("Объёмный туман"),TEXT("Осадки"),TEXT("Угол обзора"),TEXT("Чувствительность"),TEXT("Звук, %"),TEXT("Подсказки"),TEXT("Назначение клавиш")};
        if(N==10)return Lines[N];
        FString Val=(N>=1&&N<=5)||N==9?(Options[N]?TEXT("Вкл"):TEXT("Выкл")):FString::FromInt(Options[N]);
        return FString::Printf(TEXT("%s      ‹  %s  ›"),Lines[N],*Val);}
    case 5:case 6:{
        int J=Page==5?N:N+8;
        return FString::Printf(TEXT("%s      %d дос.   %d мет."),Cars[J],Costs[J][0],Costs[J][1]);}
    case 7:{
        const TCHAR* Lines[]={TEXT("Заправить  /  1 канистра"),TEXT("Починить  /  1 металл"),TEXT("Охладить  /  1 вода"),TEXT("Цвет локомотива"),TEXT("Выбрать вагон"),TEXT("Сдвинуть вперёд"),TEXT("Отцепить хвост"),TEXT("Прицепить вагон")};
        if(N==4&&Run.Cars.IsValidIndex(From))return FString::Printf(TEXT("№ %d    %s    ‹ ›"),From+1,Cars[Run.Cars[From].Kind]);
        return Lines[N];}
    case 8:case 9:return FString::Printf(TEXT("0%d     %s"),N+1,*SlotText[N]);
    case 10:return FString::Printf(TEXT("%s %s   /   на складе %d"),N<2?TEXT("Сдать"):TEXT("Взять"),N%2?TEXT("металл"):TEXT("доски"),Run.Storage[N%2]);
    case 11:return N?TEXT("Главное меню"):TEXT("Загрузить рейс");
    case 12:return FString::Printf(TEXT("%s    %s"),Controls[N],Remap==N?TEXT("Нажми клавишу"):*KeyCap(Keys[N]));
    case 13:return N?TEXT("Удалить рейс"):TEXT("Отмена");
    case 14:return N?TEXT("Перезаписать"):TEXT("Отмена");
    default:return TEXT("Назад");
    }
}
void FRailSession::Choose(int Step)
{
    int N=Row;
    if(Page==0){
        if(!N)Start(false);
        if(N==1)Menu(9);
        if(N==2)Menu(4);
        if(N==3)Menu(15);
        if(N==4)Quit=true;
    }else if(Page==3){
        if(N==4&&Linked){Disconnect();return;}
        if(N==1&&Guest){Say(TEXT("Рейс сохраняет ведущий"));return;}
        if(N==5)Quit=true;
        else {int Pages[]={2,8,4,15,0};Menu(Pages[N]);}
    }else if(Page==4){
        if(N==10){Menu(12);return;}
        if(!N)Options[0]=FMath::Clamp(Options[0]+Step*20,80,400);
        else if(N==6)Options[N]=FMath::Clamp(Options[N]+Step*5,60,110);
        else if(N==7)Options[N]=FMath::Clamp(Options[N]+Step,1,25);
        else if(N==8)Options[N]=FMath::Clamp(Options[N]+Step*5,0,100);
        else Options[N]^=1;
        SaveOptions(true);
    }else if(Page==5||Page==6){
        int J=Page==5?N:N+8;
        int C=CarAt();
        if(Run.Stock[2]<Costs[J][0]||Run.Stock[3]<Costs[J][1]){Say(TEXT("Недостаточно материалов"));return;}
        if(Page==5){
            if(Run.Cars.Num()>=64){Say(TEXT("Достигнут предел состава"));return;}
            for(auto& P:Run.Park)if(FMath::Abs(P.Parked-Centre(Run.Cars.Num()))<8){Say(TEXT("Освободи путь за составом"));return;}
            FRailCar Car;Car.Kind=J;Run.Cars.Add(Car);
            if(J==1)Run.Storage[2]+=12;
        }else{
            if(C<0||Run.Cars[C].Prop!=-1){Say(TEXT("Встань в вагон со свободным местом"));return;}
            auto& Car=Run.Cars[C];Car.Prop=N;
            float H[]={.435f,.99f,.45f,.34f};Car.Place.Z=H[N];
        }
        Run.Stock[2]-=Costs[J][0];Run.Stock[3]-=Costs[J][1];
        Say(FString(TEXT("Готово   /   "))+Cars[J]);Menu(2);
    }else if(Page==7){
        if(N==0&&Run.Stock[4]){Run.Stock[4]--;Run.Fuel+=25;Say(TEXT("Топливо +25 л"));}
        else if(N==1&&Run.Stock[3]&&Run.Condition<100){Run.Stock[3]--;Run.Condition=FMath::Min(100.f,Run.Condition+(Has(2)?55:30));Say(TEXT("Ремонт завершён"));}
        else if(N==2&&Run.Stock[1]&&Run.Condition<100){Run.Stock[1]--;Run.Condition=FMath::Min(100.f,Run.Condition+12);Say(TEXT("Котёл охлаждён"));}
        else if(N==3)Run.Paint=(Run.Paint+4+Step)%4;
        else if(N==4&&Run.Cars.Num())From=(From+Run.Cars.Num()+Step)%Run.Cars.Num();
        else if(N==5&&From>0&&Run.Cars.IsValidIndex(From)){Run.Cars.Swap(From,From-1);--From;}
        else if(N==6&&Run.Cars.Num()){
            auto C=Run.Cars.Pop();C.Parked=Centre(Run.Cars.Num());Run.Park.Add(C);From=0;Say(TEXT("Вагон остался на пути"));
        }else if(N==7){
            int J=Run.Park.IndexOfByPredicate([&](auto& C){return FMath::Abs(C.Parked-Centre(Run.Cars.Num()))<1.6f;});
            if(J<0){Say(TEXT("Подай состав ближе к вагону"));return;}
            Run.Cars.Add(Run.Park[J]);Run.Park.RemoveAt(J);Run.Cars.Last().Parked=-1;Say(TEXT("Вагон прицеплен"));
        }else Say(TEXT("Проверь запасы и состояние состава"));
    }else if(Page==8||Page==14){
        if(Page==8){Slot=N;if(FPaths::FileExists(FPlatformMisc::GetEnvironmentVariable(TEXT("LOCALAPPDATA"))/TEXT("DesertRailNative")/FString::Printf(TEXT("run-%d.sav"),N+1))||SlotText[N]!=TEXT("Свободно")){Menu(14);return;}}
        else if(!N){Menu(8);return;}
        if(Save(Slot)){Menu(2);Say(TEXT("Рейс сохранён"));}else Say(TEXT("Ошибка записи"));
    }else if(Page==9){Slot=N;Start(true);}
    else if(Page==10){
        int K=N%2;
        int& Src=N<2?Run.Stock[2+K]:Run.Storage[K];
        int& Dest=N<2?Run.Storage[K]:Run.Stock[2+K];
        if(Src&&(N>=2||Dest<40)){--Src;++Dest;}
    }else if(Page==11)Menu(N?0:9);
    else if(Page==12)Remap=N;
    else if(Page==13){if(N)DeleteSlot(Slot);Menu(9);}
    else if(Page==15)Menu(ReturnPage);
}
void FRailSession::Input(const FRailInput& I)
{
    float S=FMath::Min(I.W/1200.f,I.H/720.f);
    float X=I.X/S,Y=I.Y/S;
    int H=Rows()>9?35:48;
    int Top=Rows()>9?140:192;
    Hover=X>=48&&X<506&&Y>=Top&&Y<Top+H*Rows()?int((Y-Top)/H):-1;
    if(Hover>=0&&(CursorX!=I.X||CursorY!=I.Y))Row=Hover;
    CursorX=I.X;CursorY=I.Y;
    int Over=X>=36&&X<375&&Y>=96&&Y<96+7*56?int((Y-96)/56):-1;
    if(Panel==1){
        if(Drag>=0&&!I.Held[1]){if(Over>=0)Swap(Order[Drag],Order[Over]);Drag=-1;}
        if(I.Held[1]&&Drag<0)Angle=X;
    }
    for(int K:I.Press){
        if(!K)break;
        if(Page==16||Page==17){NetKey(K);continue;}
        if(K==119&&Linked){Disconnect();continue;}
        if(K==117&&Page==2&&!Linked&&!Guest){Menu(16);Code.Reset();continue;}
        if(K==120&&Page==0&&!Linked){Menu(17);HostIP.Reset();Code.Reset();continue;}
        if(Remap>=0){
            if(K!=27&&K>6&&K<112&&K!=13){
                for(int& Key:Keys)if(Key==K)Key=Keys[Remap];
                Keys[Remap]=K;SaveOptions(true);
            }
            Remap=-1;continue;
        }
        if(Page==1){if(K==13||K==32||K==27||K==1){Menu(2);if(Voice.IsValid())Voice->Stop();}continue;}
        if(Page!=2){
            if(K==27){
                if(Page==4||Page==9||Page==15)Menu(ReturnPage);
                else if(Page==8)Menu(3);
                else if(Page==12)Menu(4);
                else if(Page==13){int Back=ReturnPage;Menu(9);ReturnPage=Back;}
                else if(Page==14)Menu(8);
                else if(Page==11)Menu(0);
                else if(Page)Menu(2);
            }else if(K==38||K==40)Row=(Row+Rows()+(K==38?-1:1))%Rows();
            else if(Page==9&&K==46){Slot=Row;Menu(13);}
            else if(K==13||(K==1&&Hover>=0)||((Page==4||Page==7)&&(K==37||K==39))){
                if(K==1)Row=Hover;
                if((Page==0&&Row==3)||(Page==3&&Row==3))ReturnPage=Page;
                Choose(K==37?-1:1);
            }
            continue;
        }
        if(Cut>0){if(K==27||K==13)Cut=0;continue;}
        if(Panel){
            if(K==27||K==Keys[7]||K==77||K==13){Panel=0;Drag=-1;continue;}
            if(K==1&&Over>=0){Item=Over;Drag=Over;}
            if(K>=49&&K<=55)Item=K-49;
            if(K==38||K==40)Item=(Item+(K==38?6:1))%7;
            continue;
        }
        if(K==27){Menu(3);continue;}
        if(Guest&&(K==82||K==71||K==Keys[11]||K==81)){Say(TEXT("Составом управляет ведущий"));continue;}
        if(K==112){ReturnPage=2;Menu(15);continue;}
        if(K==Keys[7])Panel=1;
        else if(K==77)Panel=2;
        else if(K==Keys[4])Interact(true);
        else if(K==Keys[6]&&Aboard){Cab=!Cab;Yaw=0;Pitch=Cab?0:-12;}
        else if(K==Keys[10]&&Aboard&&Speed<.2f)Run.Reverse=!Run.Reverse;
        else if(K==Keys[5]&&!Aboard&&Jump==0)Jump=7;
        else if(K==Keys[8]){
            if(Run.Charge<=0&&Run.Stock[6]){--Run.Stock[6];Run.Charge=100;}
            Lamp=Run.Charge>0&&!Lamp;
        }
        else if(K==Keys[9]){Radio=!Radio;Roll=0;if(!Radio&&Effect.IsValid())Effect->Stop();Say(Radio?TEXT("Радио включено"):TEXT("Радио выключено"));}
        else if(K==Keys[11]&&Speed<.1f&&GapToTrain()<6)Menu(5);
        else if(K==1)Fire();
        else if(K==49&&Run.Stock[0]){--Run.Stock[0];Run.Food=FMath::Min(100.f,Run.Food+44);Run.Health=FMath::Min(100.f,Run.Health+8);}
        else if(K==50&&Run.Stock[1]){--Run.Stock[1];Run.Water=FMath::Min(100.f,Run.Water+55);}
        else if(K==76)Run.Lights=!Run.Lights;
        else if(K==72){Audio(TEXT("horn"),false);Spawn=0;}
        else if(K==82&&Speed<.1f&&(GapToTrain()<7||CarAt()>=0))Menu(7);
        else if(K==81&&Aboard){
            int Id=FMath::FloorToInt((Run.Train+2280-225)/2280);
            if(Id>0){if(Run.Left.Contains(Id))Run.Left.Remove(Id);else Run.Left.Add(Id);Say(Run.Left.Contains(Id)?TEXT("Стрелка влево"):TEXT("Стрелка вправо"));}
        }
        else if(CarAt()>=0){
            int J=CarAt();auto& Car=Run.Cars[J];
            if(K==71)Menu(6);
            if(K==79)Car.Closed=!Car.Closed;
            if(K==80)Car.Paint=(Car.Paint+1)%4;
            if(K==88)Player.Z=4.2f;
            if(Car.Prop>=0){
                if(K==37||K==39)Car.Place.Y=FMath::Clamp(Car.Place.Y+(K==37?-.2f:.2f),-1.f,1.f);
                if(K==38||K==40)Car.Place.X=FMath::Clamp(Car.Place.X+(K==38?.2f:-.2f),-2.6f,2.6f);
                if(K==90)Car.Rotation.Yaw+=15;
                if(K==89)Car.Rotation.Pitch+=15;
                if(K==85)Car.Rotation.Roll+=15;
                if(K==46){Run.Stock[2]+=Costs[8+Car.Prop][0];Run.Stock[3]+=Costs[8+Car.Prop][1];Car.Prop=-1;}
            }
        }
    }
}
void FRailSession::TrainAudio(){Audio(TEXT("rail"),false);}
bool FRailSession::Tick(const FRailInput& I,FRailFrame& Frame)
{
    if(Models.Num()<40)return false;
    float Dt=I.Focus?FMath::Clamp(I.Dt,0.f,.06f):0;
    Time+=Dt;MessageTime-=Dt;
    Network(Dt,I);
    if(I.Focus)Input(I);
    if(Page==1){
        float Before=Intro;Intro+=Dt;
        if(Before<100&&Intro>=100)Audio(TEXT("driver-intro"));
        if(Before<114&&Intro>=114)Audio(TEXT("lida-radio"));
        if(Intro>=136)Menu(2);
    }
    if(Page==2&&!Panel&&Dt>0){
        if(Radio&&(!Effect.IsValid()||!Effect->IsPlaying()))Audio(FMath::FRand()<.015f?TEXT("secret-radio"):TEXT("music"),false);
        Simulate(I,Dt);
    }
    Landscape();Scene(Frame);
    return !Quit;
}
void FRailSession::Preview(int Frame)
{
    if(!Sandbox)return;
    if(Frame==226){
        Run=FRailRun();Run.Clock=27;Run.Stock[2]=Run.Stock[3]=200;
        for(int Type:{4,6,1,7,0,3,5,2}){Menu(5);Row=Type;Choose(1);}
        Run.Cars[1].Crop=60;
        Run.Train=34;Speed=0;Page=2;Aboard=true;Cab=false;
        Pitch=-8;Yaw=-51;MessageTime=0;
    }
    if(Frame==258){Aboard=false;Player={18,10,1.35f};Yaw=-81;Pitch=-7;}
    if(Frame==292){Run.Train=402;Run.Stage=2;Player={395,Rail(404)+12,0};Yaw=48;Pitch=-4;Enemies.Add({Player+FVector(5,4,0),0});}
    if(Frame==322){Run.Train=1170;Run.Stage=3;Run.Clock=55;Aboard=true;Yaw=23;Pitch=-14;Enemies.Reset();}
    if(Frame==356){Run.Train=2060;Run.Weather=15;Run.Clock=27;Yaw=-47;Pitch=-10;}
    if(Frame==388){Run.Train=1100;Run.Weather=6;Run.Clock=45;Yaw=-64;Pitch=-9;}
    if(Frame==420){Run.Train=670;Run.Clock=48;Run.Weather=0;Yaw=-29;Pitch=-12;}
    if(Frame==452){Run.Train=2285;Player={2300,-85,Ground(2300,-85)};Aboard=false;Yaw=87;Pitch=-10;Options[0]=400;}
}
