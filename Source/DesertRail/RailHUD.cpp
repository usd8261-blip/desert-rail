#include "RailSession.h"
#include "RailMode.h"
#include "Engine/Engine.h"
#include "Engine/Font.h"
namespace {
struct FPrologueCard{float At;const TCHAR* Title;const TCHAR* Body;};
const FPrologueCard Cards[]={
    {0.00f,TEXT("ПРОЛОГ"),TEXT("До следующей пятницы")},
    {4.00f,TEXT("ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ"),TEXT("Последний раз Коля видел сына за кухонным столом.\nМишка в одной футболке возился с игрушечным паровозом.\nКолесо отвалилось ещё неделю назад.")},
    {13.00f,TEXT("ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ"),TEXT("— Пап, а ты сегодня опять уезжаешь?\n— Ага. В пятницу вернусь.\n— Ты в прошлый раз тоже так говорил.")},
    {20.00f,TEXT("ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ"),TEXT("Лида усмехнулась у плиты.\n— Слышал? Уже и ребёнок тебе не верит.\nКоля отставил чашку и присел рядом с сыном.")},
    {28.00f,TEXT("ВОСКРЕСЕНЬЕ   /   СЕВЕРНАЯ"),TEXT("— Давай так. Вернусь — вместе починим.\nИ в кабине тебя прокачу.\n— Правда?  — Честное слово.")},
    {35.00f,TEXT("ВОСКРЕСЕНЬЕ   /   У ДВЕРИ"),TEXT("Лида сунула ему в карман фотографию. Они втроём у озера,\nпрошлым летом. Мишка зажмурился от солнца.\n— А то забудешь, как мы выглядим.")},
    {44.00f,TEXT("ВОСКРЕСЕНЬЕ   /   У ДВЕРИ"),TEXT("Коля поцеловал жену в щёку и вышел.\nУже с лестницы услышал привычное\n«Коль! Дверь!»")},
    {51.00f,TEXT("ПОНЕДЕЛЬНИК   /   В РЕЙСЕ"),TEXT("На станции задержали грузовой состав.\nДиспетчер сказал, что на перегоне работают врачи.\nВо вторник перестали ходить пассажирские.")},
    {59.00f,TEXT("СРЕДА   /   ПОСЛЕДНИЙ ЗВОНОК"),TEXT("Лида говорила тихо. За её спиной кто-то кричал.\n— Коль, ты когда домой?\n— В пятницу. А что случилось?")},
    {66.00f,TEXT("СРЕДА   /   ПОСЛЕДНИЙ ЗВОНОК"),TEXT("— Серёгу из третьего дома увезли. Он на жену бросился.\nГоворят, заболел чем-то. В школе уроки отменили.\n— Лид, закройтесь пока. Я попробую отпроситься.")},
    {75.00f,TEXT("СРЕДА   /   ПОСЛЕДНИЙ ЗВОНОК"),TEXT("— Ты только осторожнее там, ладно?\nКоля обещал перезвонить вечером.\nК вечеру связь пропала.")},
    {82.00f,TEXT("ЧЕТВЕРГ   /   НА ПУТЯХ"),TEXT("Посреди путей стоял Петрович. Коля узнал его по жилету.\nКарман зашит белыми нитками. Девять лет вместе отработали.\nКоля дал гудок. Потом ещё один. Ударил по тормозам.")},
    {92.00f,TEXT("ЧЕТВЕРГ   /   НА ПУТЯХ"),TEXT("Петрович медленно повернулся.\nОдной половины лица у него почти не было.\nТак Коля впервые увидел заражённого.")},
    {100.00f,TEXT("ПЯТНИЦА   /   КАБИНА"),TEXT("Раньше в эфире с утра до ночи ругались.")},
    {103.17f,TEXT("ПЯТНИЦА   /   КАБИНА"),TEXT("Три дня тишины.")},
    {105.18f,TEXT("ПЯТНИЦА   /   КАБИНА"),TEXT("Хоть бы кто выругался.")},
    {108.00f,TEXT("ПЯТНИЦА   /   КАБИНА"),TEXT("Сегодня он должен был быть дома.\n— Северная, приём. Ответьте хоть кто-нибудь.\nКоля уже потянулся выключить рацию.")},
    {114.00f,TEXT("ПЯТНИЦА   /   ЛИДА"),TEXT("Коль, у Северной тормозни. Я тебе на площади оставила…")},
    {119.00f,TEXT("ПЯТНИЦА   /   КАБИНА"),TEXT("— Лид, повтори! Где Мишка? Лида!\nОн ещё несколько минут держал кнопку передачи.")},
    {125.00f,TEXT("ПЯТНИЦА   /   РАССВЕТ"),TEXT("Коля поправил фотографию под стеклом приборной панели\nи положил руку на рычаг. За окном уже светало.")},
    {132.00f,TEXT("ПЫЛЬНЫЙ ПЕРЕГОН   /   ГЛАВА ПЕРВАЯ"),TEXT("Последний сигнал")},
};
}
void FRailSession::Draw(ARailHUD& H,float Width,float Height)
{
    float S=FMath::Min(Width/1200,Height/720),W=Width/S,B=Height/S;
    const FLinearColor Ink(.005f,.011f,.019f,.93f),Paper(.92f,.93f,.89f),Gold(1,.42f,.09f),Mint(.17f,.83f,.68f),Muted(.47f,.61f,.69f),Tile(.025f,.045f,.061f,.9f);
    auto Rect=[&](float X,float Y,float A,float D,FLinearColor C){H.DrawRect(C,X*S,Y*S,A*S,D*S);};
    auto Text=[&](float X,float Y,float Size,const FString& Line,FLinearColor C){
        auto* Font=GEngine->GetLargeFont();
        float A=0,D=0;
        H.GetTextSize(TEXT("ПдHg"),A,D,Font,1.f);
        H.DrawText(Line,C,X*S,Y*S,Font,S*Size/FMath::Max(1.f,D),false);
    };
    auto CentreText=[&](float Y,const FString& T){
        float A=0,D=0;
        H.GetTextSize(T,A,D,GEngine->GetLargeFont(),1.f);
        float Length=A*21/FMath::Max(1.f,D);
        Rect((W-Length)/2-18,Y-8,Length+36,39,Ink);
        Text((W-Length)/2,Y,21,T,Paper);
    };
    if(Page==16||Page==17){
        Rect(130,100,W-260,500,Ink);
        Text(175,145,35,Page==16?TEXT("Открыть рейс для друзей"):TEXT("Подключиться к рейсу"),Paper);
        if(Page==17)Text(175,219,24,TEXT("IPv4     ")+HostIP,Row==0?Gold:Muted);
        Text(175,280,24,TEXT("Код рейса     ")+Code,Row==1||Page==16?Gold:Muted);
        Text(175,374,19,TEXT("6 цифр     /     До 4 игроков по локальной сети или VPN"),Paper);
        Text(175,410,19,TEXT("Только для доверенной сети. UDP 38572. Код передаётся открыто."),Muted);
        Text(175,500,20,TEXT("Tab    Поле          Enter    Продолжить          Esc    Назад"),Gold);
    }else if(Page==1){
        const FPrologueCard* Card=Cards;
        for(auto& K:Cards)if(Intro>=K.At)Card=&K;
        Rect(0,0,W,68,Ink);Rect(0,B-205,W,205,Ink);
        Text(54,22,18,TEXT("ПЫЛЬНЫЙ ПЕРЕГОН     /     ПРОЛОГ"),Gold);
        Text(W-250,22,18,TEXT("Enter    Пропустить"),Muted);
        Text(65,B-178,19,Card->Title,Gold);
        TArray<FString> Lines;FString(Card->Body).ParseIntoArrayLines(Lines);
        for(int J=0;J<Lines.Num();J++)Text(64,B-140+32*J,26,Lines[J],Paper);
        Rect(0,B-4,W*Intro/136,4,Gold);return;
    }
    if(Page!=2){
        const TCHAR* Titles[]={TEXT("Пыльный перегон"),TEXT(""),TEXT(""),TEXT("Пауза"),TEXT("Настройки"),TEXT("Вагоны"),TEXT("Мебель"),TEXT("Состав"),TEXT("Сохранить рейс"),TEXT("Выбрать рейс"),TEXT("Склад"),TEXT("Рейс окончен"),TEXT("Управление"),TEXT("Удалить рейс?"),TEXT("Заменить рейс?"),TEXT("Памятка")};
        Rect(0,0,552,B,Ink);Rect(48,44,35,3,Gold);
        Text(96,34,17,TEXT("СЕВЕРНАЯ      /      ПОСЛЕДНИЙ СИГНАЛ"),Mint);
        Text(46,66,Page==0?47:41,Titles[Page],Paper);
        if(Page==5||Page==6||Page==7||Page==10)Text(50,130,19,FString::Printf(TEXT("Доски  %d     Металл  %d     Канистры  %d"),Run.Stock[2],Run.Stock[3],Run.Stock[4]),Gold);
        if(Page==13||Page==14)Text(50,130,20,SlotText[Slot],Gold);
        if(Page==0)Text(50,480,19,TEXT("F9    Подключиться к друзьям"),Mint);
        if(Page==0)Text(50,135,18,TEXT("ИСТОРИЯ КОЛИ     /     ГЛАВА 01"),Muted);
        int HeightRow=Rows()>9?35:48,Top=Rows()>9?140:192;
        for(int J=0;J<Rows();J++){
            float Y=Top+J*HeightRow;
            Rect(48,Y,458,HeightRow-4,J==Row?Gold:Tile);
            Text(66,Y+(HeightRow-27)/2,21,Label(J),J==Row?Ink:Paper);
            if(J==Row)Text(476,Y+(HeightRow-26)/2,20,TEXT("›"),Ink);
        }
        if(Page==15){
            const TCHAR* Help[]={TEXT("W S    Тяга и тормоз     V    Реверс"),TEXT("C    Кабина    E    Действие    H    Гудок"),TEXT("B    Крафт    R    Состав и ремонт"),TEXT("I    Рюкзак    M    Карта    F    Фонарь"),TEXT("1    Еда    2    Вода    ЛКМ    Огонь"),TEXT("T    Радио    L    Свет    Q    Стрелка"),TEXT("В вагоне    G    Мебель    X    Крыша"),TEXT("O    Дверь    P    Цвет    Del    Разобрать"),TEXT("Стрелки    Двигать    Z Y U    Вращать"),TEXT("F6    Открыть рейс     F8    Закрыть")};
            for(int J=0;J<10;J++)Text(52,260+36*J,20,Help[J],Paper);
        }
        if(Page==9)Text(52,484,20,TEXT("Delete    Удалить выбранный рейс"),Gold);
        Text(50,B-85,17,Page==0?TEXT("UNREAL ENGINE 4.27    /    C++    /    2.0.0"):TEXT("Enter    Выбрать         Esc    Назад"),Muted);
    }else if(Cut>0){
        Rect(0,0,W,76,Ink);Rect(0,B-92,W,92,Ink);
        Text(60,B-68,32,TEXT("Северная    /    Площадь у школы"),Paper);
        Text(W-235,B-60,18,TEXT("Enter    Пропустить"),Muted);
    }else if(Panel==1){
        const TCHAR* Names[]={TEXT("Консервы"),TEXT("Вода"),TEXT("Доски"),TEXT("Металл"),TEXT("Канистры"),TEXT("Патроны"),TEXT("Батарейки")};
        Rect(0,0,410,B,Ink);Text(36,37,35,TEXT("Рюкзак"),Paper);
        for(int J=0;J<7;J++){
            int N=Order[J];float Y=96+J*56;
            Rect(36,Y,339,50,J==Item?Gold:Tile);
            Text(52,Y+12,21,FString::Printf(TEXT("%d     %s"),J+1,Names[N]),J==Item?Ink:Paper);
            Text(315,Y+12,21,FString::FromInt(Run.Stock[N]),J==Item?Ink:Mint);
        }
        Text(448,40,19,TEXT("ОСМОТР ПРЕДМЕТА"),Mint);
        Text(448,72,33,Names[Order[Item]],Paper);
        Text(38,B-78,20,FString::Printf(TEXT("Фонарь   %d%%"),int(Run.Charge)),Mint);
        Text(448,B-78,19,TEXT("ЛКМ    Перетащить в списке или вращать модель"),Paper);
        Text(38,B-44,18,TEXT("Esc    Закрыть"),Muted);
    }else if(Panel==2){
        Rect(110,62,W-220,B-124,Ink);Text(162,100,34,TEXT("Карта железной дороги"),Paper);
        const TCHAR* Names[]={TEXT("Город"),TEXT("Северная"),TEXT("Тоннель"),TEXT("Озеро"),TEXT("Вокзал"),TEXT("Мост"),TEXT("Бункер"),TEXT("Затопленная деревня"),TEXT("Больница"),TEXT("Лёд"),TEXT("Блокпост"),TEXT("Нефтебаза")};
        int Places[]={144,404,793,967,1040,1196,1440,1696,1960,2140,2424,3320};
        int J=0;
        for(int K=int(Run.Train/4560);K<int(Run.Train/4560)+3&&J<8;K++)for(int N=0;N<12&&J<8;N++){
            if(N==1&&K)continue;
            int D=Places[N]+K*4560-int(Run.Train);if(D<-45)continue;
            int Y=177+J*48;Rect(178,Y,3,48,Muted);Rect(172,Y+9,15,15,Gold);
            Text(218,Y,23,Names[N],Paper);Text(W-368,Y,22,FString::Printf(TEXT("%+d м"),D),Mint);J++;
        }
        Text(164,B-122,19,TEXT("Esc     Вернуться в рейс"),Muted);
    }else{
        Rect(20,20,233,149,Ink);
        auto Bar=[&](float Y,const TCHAR* Caption,float Value,FLinearColor C){
            Text(34,Y,17,Caption,Paper);Rect(122,Y+7,111,6,Tile);Rect(122,Y+7,1.11f*FMath::Clamp(Value,0.f,100.f),6,C);
        };
        Bar(34,TEXT("Здоровье"),Run.Health,FLinearColor(1,.22f,.13f));Bar(59,TEXT("Сытость"),Run.Food,Gold);Bar(84,TEXT("Вода"),Run.Water,FLinearColor(.18f,.64f,1));
        Text(34,112,17,FString::Printf(TEXT("1   Еда  %d      2   Вода  %d"),Run.Stock[0],Run.Stock[1]),Paper);
        Text(34,137,17,FString::Printf(TEXT("Доски  %d      Металл  %d"),Run.Stock[2],Run.Stock[3]),Muted);
        Rect(W-262,20,242,77,Ink);
        int Minutes=int(360+Run.Clock*9)%1440;
        Text(W-245,32,23,FString::Printf(TEXT("День %d    /    %02d:%02d"),Run.Day,Minutes/60,Minutes%60),Paper);
        Text(W-245,65,17,FString::Printf(TEXT("Патроны %d    АКБ %d%%"),Run.Stock[5],int(Run.Battery)),Mint);
        if(Linked)Text(30,242,18,TEXT("Сеть   /   K  Голос    F8  Выйти"),Gold);
        if(!Aboard)Text(W/2-5,B/2-11,19,TEXT("+"),Paper);
        Rect(W-304,B-170,284,150,Ink);
        Text(W-284,B-155,42,FString::Printf(TEXT("%02d"),int(Speed*3.6f)),Paper);
        Text(W-284,B-107,16,Run.Reverse?TEXT("НАЗАД"):TEXT("КМ/Ч"),Mint);
        Text(W-181,B-145,23,FString::Printf(TEXT("%.2f км"),Run.Train*.001f),Paper);
        Text(W-181,B-108,18,FString::Printf(TEXT("%.1f л"),Run.Fuel),Gold);
        Rect(W-284,B-78,244,2,Gold);
        Text(W-284,B-61,18,FString::Printf(TEXT("Поезд %d%%    Вагонов %d"),int(Run.Condition),Run.Cars.Num()),Paper);
        if(Run.Stage==1||Run.Stage==2){
            Rect(20,181,300,45,Ink);
            Text(34,193,18,Run.Stage==1?FString::Printf(TEXT("Северная    /    %d м"),int(Village-Run.Train)):FString(TEXT("Диктофон на площади у школы")),Gold);
        }
        if(Options[9]){
            if(!Hint.IsEmpty()&&!Aboard)CentreText(B-117,KeyCap(Keys[4])+TEXT("    ")+Hint);
            Rect(20,B-64,760,44,Ink);
            Text(36,B-52,18,Aboard?TEXT("W  Тяга     S  Тормоз     E  Выйти     C  Кабина     R  Состав     F1  Помощь     Esc  Меню"):TEXT("WASD  Ходьба     E  Действие     I  Рюкзак     M  Карта     F1  Помощь     Esc  Меню"),Paper);
        }
    }
    if(MessageTime>0)CentreText(B-188,Message);
}