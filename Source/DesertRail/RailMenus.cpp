#include "RailSession.h"
#include "RailMode.h"
#include "RailOnline.h"
#include "Components/AudioComponent.h"

namespace {
const TCHAR* Cars[]={TEXT("Платформа"),TEXT("Цистерна"),TEXT("Мастерская"),TEXT("Прожектор"),TEXT("Крытый вагон"),TEXT("Склад"),TEXT("Теплица"),TEXT("Энергоблок"),TEXT("Медвагон"),TEXT("Стол"),TEXT("Шкаф"),TEXT("Стул"),TEXT("Сундук")};
const int Costs[][2]={{4,6},{5,8},{7,9},{4,10},{8,8},{9,7},{7,6},{6,12},{8,10},{3,1},{5,2},{2,0},{3,2}};
}
FString FRailSession::KeyCap(int K){
    switch(K){
    case 13:return TEXT("Enter");case 1:return TEXT("ЛКМ");case 2:return TEXT("ПКМ");case 4:return TEXT("СКМ");
    case 5:return TEXT("М4");case 6:return TEXT("М5");case 8:return TEXT("Backspace");
    case 16:return TEXT("Shift");case 17:return TEXT("Ctrl");case 32:return TEXT("Пробел");
    case 33:return TEXT("PgUp");case 34:return TEXT("PgDn");case 35:return TEXT("End");case 36:return TEXT("Home");
    case 37:return TEXT("←");case 38:return TEXT("↑");case 39:return TEXT("→");case 40:return TEXT("↓");
    case 45:return TEXT("Ins");case 46:return TEXT("Del");case 190:return TEXT(".");
    }
    if(K>=112&&K<=123)return FString::Printf(TEXT("F%d"),K-111);
    if(K>=96&&K<=105)return FString::Printf(TEXT("Num %d"),K-96);
    return FString::Chr(K);
}
void FRailSession::Menu(int32 Next)
{
    if((Next==4&&Page!=12)||(Next==9&&Page!=13))ReturnPage=Page;
    if(Next==16||Next==17)Online()->Choose(URailOnline::Direct,Next==16);
    Page=Next;Row=0;Panel=0;Hover=-1;Remap=Conflict=-1;KeyTab=0;
    if(Page==0||Page==8||Page==9)Refresh();
}
void FRailSession::Start(bool Resume)
{
    FRailRun Next;
    if(Resume&&!Load(Slot,Next)){Say(TEXT("В этом слоте нет сохранения"));return;}
    if(!Resume)Next.Seed=FMath::RandRange(1,65535);
    Run=MoveTemp(Next);
    Fell.Reset();Damage.Reset();Pins.Reset();Log.Reset();Down=false;CrewMenu=0;
    Clouds.Reset();Marks.Reset();ExhaustDelay=LastSpeed=0;LastHeading=Heading(Run.Train);
    Swing=SwingRate=FVector2D::ZeroVector;
    Aboard=true;Riding=Cab=Lamp=Radio=false;Speed=Yaw=Intro=Cut=MessageTime=Note=Jump=0;Pitch=-12;
    ExitSide=1;Player={Run.Train,Rail(Run.Train),Deck};
    Enemies.Reset();Menu(Resume?2:1);Landscape();
}
FBox2D FRailSession::MenuButton(int N,float W,float H)const
{
    float X=Page==0?W*.09f:W/2-181,Y=(H-720)/2;
    float A=362,D=48;
    if(Page==0){
        Y+=322+N*57;
        if(ReadySlot()&&N>=4){Y-=57*(N-4);A=N==4?209:145;if(N==5)X+=217;}
    }else{
        Y+=285+(N>=2?N-1:N)*57;
        if(N==1||N==2){A=177;if(N==2)X+=185;}
    }
    return FBox2D(FVector2D(X,Y),FVector2D(X+A,Y+D));
}
int32 FRailSession::Rows()const
{
    if(Page==0)return ReadySlot()?6:4;
    if(Page==12||Page==15){
        int N=0;while(RailKey::Tabs[KeyTab][N]!=RailKey::Count)++N;
        return N;
    }
    const int Sizes[]={6,0,0,6,11,9,4,8,5,5,4,2,0,2,2,0,0,0};
    return Sizes[Page];
}
FString FRailSession::Label(int32 N)const
{
    switch(Page){
    case 0:{
        const TCHAR* Lines[]={TEXT("Продолжить рейс"),TEXT("Новый рейс"),TEXT("Игра по сети"),TEXT("Настройки"),TEXT("Удалить рейс"),TEXT("Выход")};
        return Lines[ReadySlot()?N:N==3?5:N+1];}
    case 3:{
        const TCHAR* Lines[]={TEXT("Продолжить рейс"),TEXT("Сохранить"),TEXT("Сохранить как…"),TEXT("Сохранить и выйти в меню"),TEXT("Настройки"),TEXT("Выйти из игры")};
        return Guest&&N==3?TEXT("Выйти в меню"):Lines[N];}
    case 4:{
        const TCHAR* Lines[]={TEXT("Дальность, м"),TEXT("Тени"),TEXT("Детали поверхностей"),TEXT("Отражения"),TEXT("Объёмный туман"),TEXT("Осадки"),TEXT("Угол обзора"),TEXT("Чувствительность"),TEXT("Звук, %"),TEXT("Подсказки"),TEXT("Назначение клавиш")};
        return Lines[N];
    }
    case 5:case 6:{
        int J=Page==5?N:N+9;
        return Cars[J];}
    case 7:{
        const TCHAR* Lines[]={TEXT("Заправить  /  1 канистра"),TEXT("Починить  /  1 металл"),TEXT("Охладить  /  1 вода"),TEXT("Цвет локомотива"),TEXT("Выбрать вагон"),TEXT("Сдвинуть вперёд"),TEXT("Отцепить хвост"),TEXT("Прицепить вагон")};
        if(N==4&&Run.Cars.IsValidIndex(From))return FString::Printf(TEXT("№ %d    %s    ‹ ›"),From+1,Cars[Run.Cars[From].Kind]);
        return Lines[N];}
    case 8:case 9:return FString::Printf(TEXT("0%d     %s"),N+1,*SlotText[N]);
    case 10:return FString::Printf(TEXT("%s %s   /   на складе %d"),N<2?TEXT("Сдать"):TEXT("Взять"),N%2?TEXT("металл"):TEXT("доски"),Run.Storage[N%2]);
    case 11:return N?TEXT("Главное меню"):TEXT("Загрузить рейс");
    case 12:case 15:return RailKey::Bindings[RailKey::Tabs[KeyTab][N]].Name;
    case 13:return N?TEXT("Удалить рейс"):TEXT("Отмена");
    case 14:return N?(NewConfirm?TEXT("Начать заново"):TEXT("Перезаписать")):TEXT("Отмена");
    default:return TEXT("Назад");
    }
}
int FRailSession::Cost(int N,int Resource)const
{
    return Costs[Page==5?N:N+9][Resource];
}
void FRailSession::Choose(int Step)
{
    int N=Row;
    if(Page==0){
        int Action=ReadySlot()?N:N==3?5:N+1;
        if(Action==0)Start(true);
        if(Action==1){
            if(ReadySlot()){NewConfirm=true;Menu(14);}else Start(false);
        }
        if(Action==2){Menu(17);HostIP.Reset();Code.Reset();}
        if(Action==3)Menu(4);
        if(Action==4){TitleDelete=true;Menu(13);}
        if(Action==5)Quit=true;
    }else if(Page==3){
        if(!N)Menu(2);
        else if((N==1||N==2)&&Guest)Say(TEXT("Рейс сохраняет ведущий"));
        else if(N==2)Menu(8);
        else if(N==4)Menu(4);
        else if(N==5)Quit=true;
        else if(!Guest&&!Save(Slot))Say(TEXT("Ошибка записи"));
        else if(N==1){Menu(2);Say(TEXT("Рейс сохранён"));}
        else if(Linked)Disconnect();
        else Menu(0);
    }else if(Page==4){
        if(N==10){Menu(12);return;}
        if(!N)Options[0]=FMath::Clamp(Options[0]+Step*20,80,400);
        else if(N==6)Options[N]=FMath::Clamp(Options[N]+Step*5,60,110);
        else if(N==7)Options[N]=FMath::Clamp(Options[N]+Step,1,25);
        else if(N==8)Options[N]=FMath::Clamp(Options[N]+Step*5,0,100);
        else Options[N]^=1;
        SaveOptions(true);
    }else if(Page==5||Page==6){
        int J=Page==5?N:N+9;
        int C=CarAt();
        if(Run.Stock[2]<Costs[J][0]||Run.Stock[3]<Costs[J][1]){Say(TEXT("Недостаточно материалов"));return;}
        if(Page==5){
            if(Run.Cars.Num()>=64){Say(TEXT("Достигнут предел состава"));return;}
            for(auto& P:Run.Park)if(FMath::Abs(P.Parked-Centre(Run.Cars.Num()))<PitchCar-.05f){Say(TEXT("Освободи путь за составом"));return;}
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
        else if(N==1&&Run.Stock[3]&&Run.Condition<100){Run.Stock[3]--;Run.Condition=FMath::Min(100.f,Run.Condition+(Has(2)?55:30)+(Online()->Job==2?20:0));Say(TEXT("Ремонт завершён"));}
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
        if(NewConfirm){NewConfirm=false;if(N)Start(false);else Menu(0);return;}
        if(Page==8){Editing=Slot;Slot=N;if(SlotExists(N)||SlotText[N]!=TEXT("Свободно")){Menu(14);return;}}
        else if(!N){Slot=Editing;Menu(8);return;}
        if(Save(Slot)){Menu(2);Say(TEXT("Рейс сохранён"));}else Say(TEXT("Ошибка записи"));
    }else if(Page==9){Slot=N;Start(true);}
    else if(Page==10){
        int K=N%2;
        int& Src=N<2?Run.Stock[2+K]:Run.Storage[K];
        int& Dest=N<2?Run.Storage[K]:Run.Stock[2+K];
        if(Src&&(N>=2||Dest<40)){--Src;++Dest;}
    }else if(Page==11)Menu(N?0:9);
    else if(Page==12||Page==15)Remap=RailKey::Tabs[KeyTab][N];
    else if(Page==13){if(N)DeleteSlot(Slot);Menu(TitleDelete?0:9);TitleDelete=false;}

}
void FRailSession::Input(const FRailInput& I)
{
    const FRailLayout L(I.W,I.H,Page);
    float X=I.X/L.Scale,Y=I.Y/L.Scale,BaseY=(L.H-720)*.5f;
    const bool Controls=Page==12||Page==15;
    Hover=L.Hit(X,Y,Rows());
    if(Page==0||Page==3){
        Hover=-1;
        for(int J=0;J<Rows();J++)if(MenuButton(J,L.W,L.H).IsInside(FVector2D(X,Y)))Hover=J;
    }
    if(Remap<0&&Hover>=0&&(CursorX!=I.X||CursorY!=I.Y))Row=Hover;
    CursorX=I.X;CursorY=I.Y;
    int Over=X>=48&&X<434&&Y>=BaseY+149&&Y<BaseY+149+7*62?int((Y-BaseY-149)/62):-1;
    if(Panel==1){
        if(Drag>=0&&!I.Held[1]){if(Over>=0)Swap(Order[Drag],Order[Over]);Drag=-1;}
        if(I.Held[1]&&Drag<0)Angle=X;
    }
    for(int K:I.Press){
        if(!K)break;
        if(Page==16||Page==17){
            if(K==1)NetClick(X-L.W/2+390,Y-BaseY);
            else NetKey(K);
            continue;
        }
        if(Remap>=0){
            if(K==27){Remap=Conflict=-1;return;}
            if(Conflict>=0){
                if(K==13){Swap(Keys[Remap],Keys[Conflict]);SaveOptions(true);Conflict=Remap=-1;}
                return;
            }
            // The join shortcut also runs on the title screen, where a click and
            // vertical arrows already navigate the menu.
            const int JoinKey=Remap==RailKey::Join?K:Keys[RailKey::Join]==K?Keys[Remap]:Keys[RailKey::Join];
            if((K==13&&Remap!=RailKey::Chat)||(Remap==RailKey::Crew&&(K==1||K==38||K==40))||
                !RailKey::Supported(K)||JoinKey==1||JoinKey==38||JoinKey==40){
                Say(TEXT("Эта клавиша зарезервирована"));return;
            }
            for(int J=0;J<RailKey::Count;++J)if(J!=Remap&&Keys[J]==K){Conflict=J;return;}
            Bind(Remap,K);SaveOptions(true);Remap=-1;return;
        }
        if(Page==1){if(K==13||K==32||K==27||K==1){Menu(2);if(Voice.IsValid())Voice->Stop();}continue;}
        if(Page!=2){
            if(Page==0){
                int Index=-1;
                if(K==1&&Y>=BaseY+234&&Y<BaseY+273&&X>=L.W*.09f&&X<L.W*.09f+362)Index=int((X-L.W*.09f)/73);
                if(K==37||K==39)Index=(Slot+(K==37?4:1))%5;
                if(Index>=0&&Index<5){Slot=Index;Row=0;return;}
                if(K==46&&ReadySlot()){TitleDelete=true;Menu(13);return;}
            }
            if((Page==0||Page==3)&&K==Keys[RailKey::Help]&&K!=1&&K!=38&&K!=40){
                ReturnPage=Page;Menu(15);return;
            }
            if(Controls){
                if(K==37||K==39||K==9){KeyTab=(KeyTab+(K==37?3:1))%4;Row=0;return;}
                if(K==1&&X>=L.X&&X<L.X+L.Width&&Y>=L.Y-49&&Y<L.Y-6){
                    KeyTab=int((X-L.X)*4/L.Width);Row=0;return;
                }
                if(K==36||(K==1&&X>L.X+668&&X<L.X+884&&Y>=BaseY+638&&Y<BaseY+681)){
                    DefaultKeys();SaveOptions(true);Say(TEXT("Возвращены исходные клавиши"));return;
                }
            }
            if(Page==0&&K==Keys[RailKey::Join]&&K!=1&&K!=38&&K!=40&&!Linked){
                Menu(17);HostIP.Reset();Code.Reset();return;
            }
            if(K==27){
                if(Page==4||Page==9||Page==15)Menu(ReturnPage);
                else if(Page==8)Menu(3);
                else if(Page==12)Menu(4);
                else if(Page==13){Menu(TitleDelete?0:9);TitleDelete=false;}
                else if(Page==14){if(!NewConfirm)Slot=Editing;Menu(NewConfirm?0:8);NewConfirm=false;}
                else if(Page==11)Menu(0);
                else if(Page)Menu(2);
                return;
            }
            if(K==38||K==40)Row=(Row+Rows()+(K==38?-1:1))%Rows();
            else if(Page==9&&K==46){Slot=Row;Menu(13);return;}
            else if(K==13||(K==1&&Hover>=0)||((Page==4||Page==7)&&(K==37||K==39))){
                if(K==1)Row=Hover;

                const bool Adjustable=(Page==4&&Row<10)||(Page==7&&(Row==3||Row==4));
                if((K==37||K==39)&&!Adjustable)continue;
                const float Split=Page==4?L.X+L.Width-66:L.X+L.Width*.5f;
                Choose(K==37||(K==1&&Adjustable&&X<Split)?-1:1);
                return;
            }
            continue;
        }
        if(Cut>0){if(K==27||K==13)Cut=0;continue;}
        if(Panel){
            if(K==27||K==13||(K!=1&&K!=38&&K!=40&&K==Keys[Panel==1?RailKey::Bag:RailKey::Map])){
                Panel=0;Drag=-1;return;
            }
            if(Panel==1){
                if(K==1&&Over>=0){Item=Over;Drag=Over;}
                if(K>=49&&K<=55)Item=K-49;
                if(K==38||K==40)Item=(Item+(K==38?6:1))%7;
            }
            continue;
        }
        if(K==27){Menu(3);return;}
        if(K==Keys[RailKey::Leave]&&Linked){Disconnect();return;}
        if(K==Keys[RailKey::Host]&&!Linked&&!Guest){Menu(16);Code.Reset();return;}
        if(Guest&&(K==Keys[RailKey::Manage]||K==Keys[RailKey::Furniture]||K==Keys[RailKey::Build]||K==Keys[RailKey::Switch])){Say(TEXT("Составом управляет ведущий"));continue;}
        if(K==Keys[RailKey::Help]){ReturnPage=2;Menu(15);KeyTab=Aboard?1:CarAt()>=0?2:0;return;}
        if(K==Keys[RailKey::Bag])Panel=1;
        else if(K==Keys[RailKey::Map])Panel=2;
        else if(K==Keys[RailKey::Use])Interact(true);
        else if(K==Keys[RailKey::View]&&Aboard){Cab=!Cab;Yaw=0;Pitch=Cab?0:-12;}
        else if(K==Keys[RailKey::Reverse]&&Aboard&&Speed<.2f)Run.Reverse=!Run.Reverse;
        else if(K==Keys[RailKey::Jump]&&!Aboard&&Jump==0)Jump=7;
        else if(K==Keys[RailKey::Torch]){
            if(Run.Charge<=0&&Run.Stock[6]){--Run.Stock[6];Run.Charge=100;}
            Lamp=Run.Charge>0&&!Lamp;
        }
        else if(K==Keys[RailKey::Radio]){Radio=!Radio;Roll=0;if(!Radio&&Effect.IsValid())Effect->Stop();Say(Radio?TEXT("Радио включено"):TEXT("Радио выключено"));}
        else if(K==Keys[RailKey::Build]&&Speed<.1f&&GapToTrain()<6)Menu(5);
        else if(K==Keys[RailKey::Shoot])Fire();
        else if(K==Keys[RailKey::Eat]&&Run.Stock[0]){--Run.Stock[0];Run.Food=FMath::Min(100.f,Run.Food+44);Run.Health=FMath::Min(100.f,Run.Health+8);}
        else if(K==Keys[RailKey::Drink]&&Run.Stock[1]){--Run.Stock[1];Run.Water=FMath::Min(100.f,Run.Water+55);}
        else if(K==Keys[RailKey::Lights])Run.Lights=!Run.Lights;
        else if(K==Keys[RailKey::Horn]){Audio(TEXT("horn"),false);Spawn=0;}
        else if(K==Keys[RailKey::Manage]&&Speed<.1f&&(GapToTrain()<7||CarAt()>=0))Menu(7);
        else if(K==Keys[RailKey::Switch]&&Aboard){
            int Id=FMath::FloorToInt((Run.Train+2280-225)/2280);
            if(Id>0){if(Run.Left.Contains(Id))Run.Left.Remove(Id);else Run.Left.Add(Id);Say(Run.Left.Contains(Id)?TEXT("Стрелка влево"):TEXT("Стрелка вправо"));}
        }
        else if(CarAt()>=0){
            int J=CarAt();auto& Car=Run.Cars[J];
            if(K==Keys[RailKey::Furniture])Menu(6);
            if(K==Keys[RailKey::Door]&&Car.HasDoors()){
                if(!Car.Closed&&FMath::Abs(LocalTrain(Player,Centre(J)).Y)>1.85f)Say(TEXT("Отойдите от двери"));
                else Car.Closed=!Car.Closed;
            }
            if(K==Keys[RailKey::Paint])Car.Paint=(Car.Paint+1)%4;
            if(K==Keys[RailKey::Roof]&&Car.Covered()){Player.Z=5.f;Jump=0;}
            if(Car.Prop>=0){
                if(K==Keys[RailKey::MoveL]||K==Keys[RailKey::MoveR])Car.Place.Y=FMath::Clamp(Car.Place.Y+(K==Keys[RailKey::MoveL]?-.2f:.2f),-1.f,1.f);
                if(K==Keys[RailKey::MoveF]||K==Keys[RailKey::MoveB])Car.Place.X=FMath::Clamp(Car.Place.X+(K==Keys[RailKey::MoveF]?.2f:-.2f),-2.6f,2.6f);
                if(K==Keys[RailKey::Yaw])Car.Rotation.Yaw+=15;
                if(K==Keys[RailKey::Pitch])Car.Rotation.Pitch+=15;
                if(K==Keys[RailKey::Roll])Car.Rotation.Roll+=15;
                if(K==Keys[RailKey::Dismantle]){Run.Stock[2]+=Costs[8+Car.Prop][0];Run.Stock[3]+=Costs[8+Car.Prop][1];Car.Prop=-1;}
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
    const bool Blocked=I.Focus&&CrewInput(I);
    if(I.Focus&&!Blocked&&!Down)Input(I);
    if(Down&&!Has(8)){Down=false;CrewMenu=0;Menu(11);}
    if(Page==1){
        float Before=Intro;Intro+=Dt;
        if(Before<100&&Intro>=100)Audio(TEXT("driver-intro"));
        if(Before<114&&Intro>=114)Audio(TEXT("lida-radio"));
        if(Intro>=136)Menu(2);
    }
    if(Page==2&&!Panel&&Dt>0){
        if(Radio&&(!Effect.IsValid()||!Effect->IsPlaying()))Audio(FMath::FRand()<.015f?TEXT("secret-radio"):TEXT("music"),false);
        if(Down){Speed=0;if(!Guest)Encounter(Dt);}
        else if(Blocked){FRailInput Empty{};Simulate(Empty,Dt);}
        else Simulate(I,Dt);
    }
    if(Page<=2&&!Panel&&Dt>0)UpdateEffects(Dt);
    Landscape();Scene(Frame);
    return !Quit;
}
void FRailSession::Preview(int Frame)
{
    if(!Sandbox)return;
    if(FParse::Param(FCommandLine::Get(),TEXT("RailFloodTest"))){
        if(Frame==2){
            Menu(2);Run=FRailRun();Run.Train=29140;Run.Day=29;Run.DayRate=1;
            Aboard=false;Pitch=-6;Yaw=90;Options[0]=200;Options[3]=1;
            Player={29056,12,0};
        }
        // Repeat the same segment after 6 origin changes, from shore and in the water.
        Run.Clock=Frame<45?91.f:34.f;Run.Weather=Frame<45?63.f:Frame<72?4.f:36.f;
        if(Frame==72){Player={29055,21,0};Pitch=-12;Yaw=73;}
        if(Frame==110){Options[3]=0;Player={29056,12,0};Yaw=90;Pitch=-6;}
        if(Frame==135)Quit=true;
        return;
    }
    if(Frame==32&&ReadySlot())Row=1;
    if(Frame==33&&NewConfirm){Row=1;Choose(1);}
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
    if(Frame==485){
        Run.Clock=32;Run.Weather=2;Options[0]=200;Enemies.Reset();
        for(const auto& S:Sites)if(S.Kind==0){
            FVector Door=S.At-FVector(0,S.At.Y<0?-1:1,0)*3.35f;
            if(!Clear(Door))UE_LOG(LogTemp,Error,TEXT("Blocked house door %d"),S.Id);
        }
        Run.Train=55;Player={49,5,0};Yaw=64;Pitch=5;
    }
    if(Frame==509){Run.Train=144;Player={146,5,0};Yaw=94;Pitch=14;}
    if(Frame==533){Run.Train=1440;Player={1442,4,0};Yaw=96;Pitch=9;}
    if(Frame==557){
        bool Walkable=true;
        for(int Step=0;Step<=104;Step++){
            float Y=15+.25f*Step;
            Walkable&=Clear({1440,Y,Ground(1440,Y)});
        }
        Walkable&=!Clear({1444,20,0})&&!Clear({1448,38,-4})&&Ground(1440,40)==-4;
        UE_LOG(LogTemp,Display,TEXT("NATIVE_BUNKER path=%d"),int(Walkable));
        if(!Walkable)UE_LOG(LogTemp,Error,TEXT("Bunker access failed"));
        Player={1440,40,-4};
        Interact(true);
        if(!Run.Loot.Remove(-12))UE_LOG(LogTemp,Error,TEXT("Bunker supplies unreachable"));
        Player={1440,29,-4};Yaw=90;Pitch=-1;
    }
    if(Frame==581){Run.Train=1040;Player={1044,6,0};Yaw=98;Pitch=9;}
    if(Frame==605){Run.Train=1960;Player={1957,5,0};Yaw=84;Pitch=18;}
    if(Frame==629){Run.Train=1696;Player={1697,10,0};Yaw=91;Pitch=3;}
    if(Frame==653){Run.Train=2424;Player={2424,6,0};Yaw=90;Pitch=8;}
    if(Frame==677){Run.Train=3320;Player={3322,7,0};Yaw=95;Pitch=11;}
    if(Frame==701){Run.Train=144;Player={143,23,0};Yaw=57;Pitch=14;}
    if(Frame==730){TestKeys();Menu(4);}
    if(Frame==754){Menu(12);}
    if(Frame==778){KeyTab=2;Row=4;}
    if(Frame==802){
        Menu(17);
        if(FParse::Param(FCommandLine::Get(),TEXT("RailOfflineTest"))){
            NetKey(37);
            UE_LOG(LogTemp,Display,TEXT("RAIL_EPIC_OFFLINE ok=%d"),int(!Online()->Available()&&!Online()->Busy()&&!Online()->Status.IsEmpty()));
        }
    }
    if(Frame==826){Menu(2);Panel=2;}
    if(Frame==850){Menu(5);Row=4;}
    if(Frame==874){Menu(9);}
    if(Frame==898){Menu(16);}
    if(Frame==922){Menu(6);Row=1;}
    if(Frame==946){
        Menu(2);TestTrain();Run.Train=80;Run.Clock=41;Run.Weather=4;
        Aboard=Cab=false;Player={90,10,0};Yaw=-138;Pitch=5;
    }
    if(Frame==970){Player={73,-14,0};Yaw=77;Pitch=4;}
    if(Frame==994){Aboard=Cab=true;Yaw=0;Pitch=-6;}
    if(Frame==1018){Aboard=Cab=false;Player={Centre(0)+2,11,0};Yaw=-101;Pitch=4;}
    if(Frame==1042){Run.Train=1211;Aboard=true;Yaw=139;Pitch=-13;}
    if(Frame==1066){Run.Train=916;Cab=false;Yaw=0;Pitch=-12;}
    if(Frame==1090){Run.Train=80;Cab=Aboard=false;Player={Centre(0),0,Deck};Yaw=0;Pitch=0;}
    if(Frame==1114){
        Player={82,-5,0};Yaw=90;Pitch=16;Enemies.Reset();Marks.Reset();
    }
    if(Frame==1118){
        Enemies.Add({FVector(82,3,2),0});
        Fire();
        const bool Blocked=Enemies.Num()==1&&Marks.Num()==1&&Marks[0].Id==0;
        UE_LOG(LogTemp,Display,TEXT("FX_OCCLUSION blocked=%d"),Blocked);
        Enemies.Reset();
    }
    if(Frame==1138){
        Player={82,-6,0};Yaw=90;Pitch=-5;
    }
    if(Frame==1141){
        Enemies.Add({FVector(82,-3,0),0});
        Fire();
        UE_LOG(LogTemp,Display,TEXT("FX_IMPACT enemies=%d marks=%d"),Enemies.Num(),Marks.Num());
        Pitch=-19;
    }
    if(Frame==1162){
        Run.Train=1008;Run.Weather=54;Run.Clock=27;
        Player={1015,10,0};Yaw=-114;Pitch=-13;
    }
    if(Frame==1186){Run.Weather=38;}
    if(Frame==1210){Run.Weather=0;Run.Clock=62;Player={Centre(0)-.7f,0,Deck};Pitch=-10;Yaw=33;SwingRate.Y=55;}
    if(Frame==1234){Aboard=true;Speed=19;Pitch=-7;Yaw=121;}
    if(Frame==1306){
        UE_LOG(LogTemp,Display,TEXT("FX_MOVING puffs=%d swing=%.2f lamps=%d"),Clouds.Num(),Swing.Size(),BulbPositions.Num());
        Speed=0;Aboard=false;Player={Centre(0)-2.9f,0,Deck};Pitch=1;Yaw=0;Run.Clock=102;
    }
}
void FRailSession::TestKeys()
{
    namespace Key=RailKey;
    bool OK=true;
    auto Tap=[&](int ButtonCode){
        FRailInput I{};I.W=1200;I.H=720;I.X=I.Y=-1;I.Press[0]=ButtonCode;Input(I);
    };
    TSet<int> Seen;
    Menu(12);
    for(KeyTab=0;KeyTab<4;KeyTab++){
        for(int J=0;J<Rows();J++){
            Row=J;
            int Id=Key::Tabs[KeyTab][J];
            Seen.Add(Id);
            Tap(13);Tap(74);
            OK&=Keys[Id]==74&&Remap==-1;
            Tap(36);
        }
    }
    OK&=Seen.Num()==Key::Count;
    KeyTab=0;Row=0;
    Tap(13);Tap(77);OK&=Conflict==Key::Map;
    Tap(27);OK&=Keys[Key::Forward]==87;
    Tap(13);Tap(77);Tap(13);
    OK&=Keys[Key::Forward]==77&&Keys[Key::Map]==87;
    TArray<uint8> Config;
    Config.Append((uint8*)Options,sizeof(Options));
    Config.Append((uint8*)Keys,sizeof(Keys));DefaultKeys();ReadOptions(Config);
    OK&=Keys[Key::Forward]==77&&Keys[Key::Map]==87;
    Config.SetNum(sizeof(Options)+12*sizeof(int32));DefaultKeys();ReadOptions(Config);
    OK&=Keys[Key::Forward]==77&&Keys[Key::Map]==87;
    Menu(2);Tap(87);OK&=Panel==2;Tap(27);OK&=Panel==0;
    DefaultKeys();Tap(112);OK&=Page==15;Tap(27);OK&=Page==2;
    Tap(117);OK&=Page==16&&Rows()==0;Tap(27);
    Menu(0);Tap(120);OK&=Page==17&&Rows()==0;Tap(27);
    MessageTime=0;
    UE_LOG(LogTemp,Display,TEXT("NATIVE_INPUT keys=%d ok=%d"),Seen.Num(),int(OK));
    if(!OK)UE_LOG(LogTemp,Error,TEXT("Control test failed"));
}

void FRailSession::TestTrain()
{
    int Checks=0,Errors=0;
    Run=FRailRun();Run.Stage=3;Speed=0;
    for(int Kind:{4,5,6,2,1,7,3,0})Run.Cars.AddDefaulted_GetRef().Kind=Kind;
    for(float D:{80.f,341.f,915.f,1224.f}){
        Run.Train=D;Aboard=false;Player.X=D;Landscape();
        for(float S:{-1.f,1.f}){
            for(int I=-1;I<Run.Cars.Num();++I){
                float X=I<0?D:Centre(I),U=I<0?CabDoor:0;
                bool OK=true;
                Player=OnTrain(X,U,S*3.98f,0);
                if(I>=0&&Run.Cars[I].HasDoors()){
                    Run.Cars[I].Closed=true;
                    OK&=!Clear(OnTrain(X,0,S*2.12f,Deck));
                    Interact(true);OK&=!Run.Cars[I].Closed;
                }
                float Last=0;
                for(int Step=0;Step<=40;++Step){
                    FVector P=OnTrain(X,U,S*(4-Step*.1f),Last);
                    float F=TrainFloor(P);
                    OK&=Clear(P)&&F>=Last&&F-Last<.36f;
                    Last=F;
                }
                Interact(true);
                OK&=Player.Z==Deck&&Last==Deck;
                if(I<0){
                    Interact(true);OK&=Aboard;Interact(true);
                    OK&=!Aboard&&LocalTrain(Player,D).Y*S>3.7f;
                }else{
                    OK&=CarAt()==I;
                    FVector A=OnTrain(X,4.7f,0,Deck),B=OnTrain(I?Centre(I-1):D,I?-4.7f:-5.8f,0,Deck);
                    for(int J=0;J<=20;J++){
                        FVector P=FMath::Lerp(A,B,J*.05f);
                        OK&=Clear(P)&&TrainFloor(P)==Deck;
                    }
                }
                Checks++;
                if(!OK){Errors++;UE_LOG(LogTemp,Error,TEXT("Boarding D=%.0f car=%d side=%.0f"),D,I,S);}
            }
        }
    }
    UE_LOG(LogTemp,Display,TEXT("NATIVE_BOARD checks=%d errors=%d"),Checks,Errors);
}
