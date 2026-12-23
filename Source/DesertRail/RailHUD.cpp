#include "RailSession.h"
#include "RailMode.h"
#include "RailOnline.h"
#include "EngineUtils.h"
#include "Misc/ScopeExit.h"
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
#include "Engine/Canvas.h"
#include "CanvasItem.h"
#include "Styling/CoreStyle.h"
#include "Framework/Application/SlateApplication.h"
#include "Fonts/FontMeasure.h"

void FRailSession::Draw(ARailHUD& H,float Width,float Height)
{
    namespace Key=RailKey;
    FRailLayout L(Width,Height,Page);
    const float S=L.Scale,W=L.W,B=L.H,Y0=(B-720)*.5f;
    using Color=FLinearColor;
    const Color Ink(.005f,.009f,.014f,.95f),White(1,.963f,.85f),Gold(1,.54f,.115f),
        Jade(.21f,.80f,.63f),Fog(.54f,.62f,.66f),Rust(1,.23f,.16f),Blue(.16f,.61f,.96f),
        Line(.72f,.81f,.86f,.18f),Glass(.004f,.009f,.013f,.78f),Tile(.035f,.055f,.065f,.8f);
    auto Rect=[&](float X,float Y,float A,float D,Color C){if(A>0&&D>0)H.DrawRect(C,X*S,Y*S,A*S,D*S);};
    auto Stroke=[&](float X,float Y,float A,float D,Color C,float Thickness=2.f){H.DrawLine(X*S,Y*S,A*S,D*S,C,Thickness*S);};
    auto Shade=[&](float X,float Extent,float Strength){
        for(int I=0;I<128;I++){
            float U=(I+.5f)/128;
            float Pixel=FMath::RoundToFloat((X+Extent*I/128)*S);
            Rect(Pixel/S,0,(FMath::RoundToFloat((X+Extent*(I+1)/128)*S)-Pixel)/S,B,Color(.003f,.006f,.009f,Strength*(1-FMath::SmoothStep(0.f,1.f,U))));
        }
    };
    auto Measure=FSlateApplication::Get().GetRenderer()->GetFontMeasureService();
    auto Font=[&](float Size,int Weight){
        return FCoreStyle::GetDefaultFontStyle(Weight==3?TEXT("BlackItalic"):Weight==2?TEXT("Black"):Weight?TEXT("Bold"):TEXT("Regular"),
            FMath::Max(7,FMath::RoundToInt(Size*S*.75f)));
    };
    auto Len=[&](const FString& T,float Size,int Weight=1){
        return Measure->Measure(T,Font(Size,Weight)).X/S;
    };
    auto Text=[&](float X,float Y,float Size,const FString& T,Color C,int Weight=1,float Anchor=0.f,float Max=0.f){
        auto Info=Font(Size,Weight);
        float A=Measure->Measure(T,Info).X/S;
        if(Max>0&&A>Max){Info=Font(Size*Max/A,Weight);A=Measure->Measure(T,Info).X/S;}
        FCanvasTextItem Glyph(FVector2D(FMath::RoundToFloat((X-A*Anchor)*S),FMath::RoundToFloat(Y*S)),FText::FromString(T),Info,C);
        // UE 4.27 checks the UFont cache type even with a Slate typeface.
        Glyph.Font=GEngine->GetLargeFont();
        H.Surface()->DrawItem(Glyph);
    };
    ON_SCOPE_EXIT {
        if(Linked&&Page==2&&!Panel&&!CrewMenu){
            auto Tag=[&](FVector Point,const FString& Title,Color Tint,bool Waypoint){
                FVector V=Camera.UnrotateVector(Point-Eye);
                if(V.X<.15f||(!Waypoint&&V.Size()>55))return;
                float Scale=W*.5f/FMath::Tan(FMath::DegreesToRadians(Options[6]*.5f))/V.X;
                float X=W*.5f+V.Y*Scale,Y=B*.5f-V.Z*Scale;
                if(X<0||X>W||Y<0||Y>B)return;
                FString Name=Waypoint?Title+FString::Printf(TEXT("  ·  %d м"),FMath::RoundToInt(V.Size())):Title;
                float A=Len(Name,16)+24;
                Rect(X-A/2,Y-33,A,27,Glass);Text(X,Y-30,16,Name,Tint,1,.5f);
                Rect(X-3,Y-3,6,6,Tint);
            };
            for(TActorIterator<ARailEngine> It(Owner->GetWorld());It;++It)if(*It!=Owner&&It->Seat>=0&&!It->InCab)
                Tag(It->SmoothPos+FVector(0,0,It->Unconscious?.65f:2.06f),It->CrewNick,It->Unconscious?Rust:Jade,false);
            for(auto& Pair:Pins){
                const auto& Pin=Pair.Value;
                if(Pin.Until<Time||Pin.Car>Run.Cars.Num())continue;
                FVector P=Pin.At;
                if(Pin.Car>=0)P=OnTrain(Pin.Car?Centre(Pin.Car-1):Run.Train,P.X,P.Y,P.Z);
                Tag(P,Pin.Name,Gold,true);
            }
            int Lines=0;
            for(int J=Log.Num()-1;J>=0&&Lines<4;--J)if(Log[J].Until>Time){
                float Y=(TouchUI?B-402:B-286)-28*Lines++;
                Rect(24,Y,508,27,Glass);Text(34,Y+3,16,Log[J].Text,White,1,0,488);
            }
        }
        if(Down){
            Rect(0,0,W,B,Color(.052f,.009f,.013f,.74f));
            Text(W/2,B/2-56,35,TEXT("Ждём помощи"),White,2,.5f);
            Text(W/2,B/2+4,20,TEXT("Товарищ может вернуть вас в строй в медицинском вагоне"),Gold,1,.5f);
        }
        float X=(W-820)/2,Y=(B-600)/2;
        if(CrewMenu){
            Rect(0,0,W,B,Color(.001f,.004f,.009f,.69f));
            Rect(X,Y,820,600,Ink);Rect(X,Y,820,4,Gold);
            const TCHAR* Head[]={TEXT(""),TEXT("Экипаж  /  Рейс"),TEXT("Жесты"),TEXT("Чат экипажа"),TEXT("Друзья")};
            Text(X+30,Y+26,28,Head[CrewMenu],White,2);
            if(CrewMenu==2){
                for(int J=0;J<72;J++){
                    float T=J*PI/36;
                    Stroke(X+410+205*FMath::Cos(T),Y+304+193*FMath::Sin(T),X+410+205*FMath::Cos(T+.08f),Y+304+193*FMath::Sin(T+.08f),Line,4);
                }
                Text(X+410,Y+292,18,TEXT("Выберите жест"),Gold,1,.5f);
            }
            if(CrewMenu==3){
                int First=FMath::Max(0,Log.Num()-5);
                for(int J=First;J<Log.Num();J++)Text(X+32,Y+79+27*(J-First),18,Log[J].Text,White,0,0,749);
                Rect(X+30,Y+224,760,51,Tile);Rect(X+30,Y+273,760,2,Jade);
                Text(X+43,Y+237,20,Draft.IsEmpty()?TEXT("Введите сообщение  ·  Tab меняет язык"):Draft+TEXT("_"),Draft.IsEmpty()?Fog:White,1,0,735);
            }
            if(CrewMenu==4){
                Text(X+421,Y+46,16,TEXT("Ваш список    /    8 мест"),Jade);
                if(!Online()->Friends.Num())Text(X+421,Y+109,16,TEXT("Добавьте товарища в общем рейсе"),Fog);
                Text(X+32,Y+363,16,Page==0?TEXT("Выберите друга для поиска рейса в EOS"):TEXT("Приглашение содержит код рейса"),Gold,1,0,366);
            }
            Text(W/2,Y+561,16,SocialNote,Gold,1,.5f,772);
        }
        for(const auto& Btn:CrewButtons(W,B)){
            const auto P=Btn.Rect.Min,A=Btn.Rect.GetSize();
            bool Selected=Btn.Id==10+Online()->Job;
            bool Hot=Btn.Rect.IsInside({CursorX/S,CursorY/S})&&Btn.Id!=0;
            if(Btn.Id)Rect(P.X,P.Y,A.X,A.Y,Selected?Jade:Hot?Gold:CrewMenu?Tile:Glass);
            Text(P.X+A.X/2,P.Y+A.Y/2-11,Btn.Id?18:16,Btn.Caption,Selected||Hot?Ink:Btn.Id?White:Fog,1,.5f,A.X-10);
        }
    };
    ON_SCOPE_EXIT {
        if(!TouchUI||CrewMenu||Down)return;
        auto Disc=[&](float X,float Y,float R,Color Fill,Color Edge){
            for(int J=0;J<36;J++){
                const float A=J*PI/18,D=(J+1)*PI/18;
                Stroke(X+R*FMath::Cos(A),Y+R*FMath::Sin(A),X+R*FMath::Cos(D),Y+R*FMath::Sin(D),Edge,2.4f);
            }
            const float Slice=(R-2)/24;
            for(int J=-24;J<24;J++){
                const float V=(J+.5f)*Slice;
                float Half=FMath::Sqrt(FMath::Max(0.f,FMath::Square(R-2)-V*V));
                const float Pixel=FMath::RoundToFloat((Y+J*Slice)*S);
                const float NextPixel=FMath::RoundToFloat((Y+(J+1)*Slice)*S);
                Rect(X-Half,Pixel/S,2*Half,(NextPixel-Pixel)/S,Fill);
            }
        };
        if(Page==2&&!Panel&&Cut<=0){
            const auto C=StickFinger<0?FVector2D(183,B-177):StickBase;
            const auto Knob=C+StickCap;
            Disc(C.X,C.Y,112,Color(.005,.013,.022,.34),Color(1,1,1,.42));
            for(int J=0;J<4;J++){
                if(Aboard&&!(J%2))continue;
                float A=J*PI/2;
                FVector2D V(FMath::Cos(A),FMath::Sin(A)),T(V.Y,-V.X);
                for(float Sign:{-1.f,1.f}){
                    auto Tail=C+V*87+T*12*Sign,Tip=C+V*99;
                    Stroke(Tail.X,Tail.Y,Tip.X,Tip.Y,White,4);
                }
            }
            if(Aboard){
                Rect(C.X-45,C.Y-149,90,25,Glass);
                Text(C.X,C.Y-148,18,TEXT("ТЯГА"),White,2,.5f);
                Rect(C.X-49,C.Y+118,98,25,Glass);
                Text(C.X,C.Y+119,18,TEXT("ТОРМОЗ"),White,2,.5f);
            }
            Stroke(C.X,C.Y,Knob.X,Knob.Y,Color(1,.62,.18,.38),19);
            Disc(Knob.X,Knob.Y,44,StickFinger<0?Color(.7,.82,.86,.46):Gold,White);
        }
        for(const auto& Btn:TouchButtons(W,B)){
            const float X=Btn.X,Y=Btn.Y,R=Btn.Radius;
            bool Active=Btn.Action>=0&&(TouchPressed&(1ull<<Btn.Action));
            if(R>0){
                Color Edge=Btn.Action==Key::Shoot||Btn.Action==Key::Horn?Gold:Btn.Action==Key::Use?Jade:White;
                Disc(X,Y,R,Active?Edge:Color(.008,.018,.024,.68),Edge);
                Color C=Active?Ink:Edge;
                if(Btn.Action==Key::Shoot){
                    for(int J=0;J<20;J++){
                        float A=J*PI/10,D=(J+1)*PI/10;
                        Stroke(X+18*FMath::Cos(A),Y-13+18*FMath::Sin(A),X+18*FMath::Cos(D),Y-13+18*FMath::Sin(D),C,3);
                    }
                    for(float Sign:{-1.f,1.f}){
                        Stroke(X+Sign*10,Y-13,X+Sign*26,Y-13,C,3);
                        Stroke(X,Y-13+Sign*10,X,Y-13+Sign*26,C,3);
                    }
                }
                Text(X,Y+(Btn.Action==Key::Shoot?14:-13),22,Btn.Caption,Active?Ink:White,2,.5f,1.76f*R);
            }else{
                Rect(X-53,Y-30,106,60,Active?Gold:Glass);
                Rect(X-49,Y+28,98,2,Active?White:Line);
                FString Caption=Btn.Caption;
                if(Btn.Action==Key::Eat||Btn.Action==Key::Drink)Caption+=FString::Printf(TEXT(" ×%d"),Run.Stock[Btn.Action==Key::Eat?0:1]);
                Text(X,Y-12,20,Caption,Active?Ink:White,1,.5f,99);
            }
        }
    };
    auto Chip=[&](float X,float Y,const FString& T,Color C){
        float A=FMath::Max(25.f,Len(T,14)+14);
        Rect(X,Y+2,A,23,Color(.01f,.018f,.024f));Rect(X,Y,A,22,C);
        Text(X+A/2,Y+2,14,T,Ink,1,.5f);return A;
    };
    auto Prompt=[&](float Y,const FString& T,Color C){
        float A=FMath::Min(W-108,Len(T,17)+42);
        Rect((W-A)/2,Y,A,43,Ink);Rect((W-A)/2,Y,3,43,C);
        Text(W/2,Y+10,17,T,White,1,.5f,A-20);
    };
    auto Chevron=[&](float X,float Y,float Direction,Color C){
        Stroke(X,Y-6,X+Direction*6,Y,C);Stroke(X+Direction*6,Y,X,Y+6,C);
    };
    auto Ring=[&](float X,float Y,float R,Color C,float Thickness){
        for(int J=0;J<24;J++){
            float A=PI*J/12,D=PI*(J+1)/12;
            Stroke(X+R*FMath::Cos(A),Y+R*FMath::Sin(A),X+R*FMath::Cos(D),Y+R*FMath::Sin(D),C,Thickness);
        }
    };
    auto Logo=[&](float X,float Y){
        for(float Side:{-1.f,1.f})Stroke(X+4*Side,Y,X+14*Side,Y+24,Gold,3);
        for(int J=0;J<3;J++)Rect(X-7-4*J,Y+3+8*J,14+8*J,2.7f,Gold);
    };
    auto Num=[](int N){return FString::FromInt(N);};
    const int Minutes=int(360+Run.Clock*9)%1440;
    FString Clock=FString::Printf(TEXT("%02d:%02d"),Minutes/60,Minutes%60);
    FString Km=FString::Printf(TEXT("%.2f км"),Run.Train*.001f);
    if(Page==1||(Cut>0&&Page==2)){
        Rect(0,0,W,68,Ink);Rect(0,B-184,W,184,Ink);
        Logo(59,21);
        Text(93,23,16,Page==1?TEXT("ПРОЛОГ"):TEXT("ПОСЛЕДНИЙ СИГНАЛ"),White);
        Text(W-50,23,16,TEXT("Enter    Пропустить"),Fog,1,1);
        if(Page==1){
            const FPrologueCard* Card=Cards;
            for(auto& K:Cards)if(Intro>=K.At)Card=&K;
            Text(W/2,B-159,15,Card->Title,Gold,1,.5f);
            TArray<FString> Lines;FString(Card->Body).ParseIntoArrayLines(Lines);
            for(int J=0;J<Lines.Num();J++)Text(W/2,B-118+32*J,24,Lines[J],White,0,.5f,W-120);
            Rect(0,B-4,W*Intro/136,4,Gold);
        }else Text(W/2,B-114,32,TEXT("Северная. Площадь у школы"),White,2,.5f);
        return;
    }
    if(Page==0||Page==3){
        const bool StartPage=Page==0;
        const Color Orange(1,.407f,.102f),Teal(.165f,.73f,.604f),Well(.016f,.031f,.049f,.98f);
        const float X=MenuButton(0,W,B).Min.X;
        auto TileBox=[&](float U,float V,float A,float D,float R,Color C){
            Rect(U,V+R,A,D-2*R,C);
            for(int I=0;I<int(R);I++){
                float M=R-FMath::Sqrt(R*R-FMath::Square(R-I-.5f));
                Rect(U+M,V+I,A-2*M,1,C);Rect(U+M,V+D-I-1,A-2*M,1,C);
            }
        };
        if(StartPage){
            Shade(0,W*.68f,.99f);
            TileBox(X,Y0+80,40,40,10,Orange);
            TileBox(X+9,Y0+85,22,22,5,Ink);
            Rect(X+13,Y0+89,14,8,Orange);
            for(float D:{-1.f,1.f}){
                Rect(X+18+D*5,Y0+101,4,3,Orange);
                Stroke(X+20+D*6,Y0+106,X+20+D*12,Y0+114,Ink,3);
            }
            Rect(X+11,Y0+110,18,2,Ink);
            Text(X+54,Y0+81,14,TEXT("БЕСКОНЕЧНЫЙ РЕЙС"),Teal);
            Text(X+54,Y0+100,13,TEXT("ВЫЖИВАНИЕ    /    1–4 ИГРОКА"),Fog);
            Text(X-3,Y0+129,48,TEXT("ПЫЛЬНЫЙ"),White,2);
            Text(X-3,Y0+173,48,TEXT("ПЕРЕГОН"),Orange,2);
            for(int J=0;J<5;J++){
                float U=X+73*J;
                TileBox(U,Y0+234,68,39,10,J==Slot?Orange:Well);
                Text(U+13,Y0+243,17,TEXT("0")+Num(J+1),J==Slot?Ink:White,2);
                Ring(U+50,Y0+253,3,J==Slot?Ink:Fog,1.5f);
                if(SlotText[J]!=TEXT("Свободно"))Rect(U+48,Y0+251,4,4,J==Slot?Ink:Teal);
            }
            Text(X,Y0+284,16,TEXT("Слот ")+Num(Slot+1)+TEXT("    ·    ")+SlotText[Slot],ReadySlot()?Teal:White,1,0,362);
            Text(W-33,B-102,14,TEXT("СБОРКА   2.4.0"),Fog,1,1);
        }else{
            Rect(0,0,W,B,Glass);
            TileBox(X-32,Y0+116,426,472,18,Ink);
            Rect(X,Y0+150,23,4,Orange);
            Text(X+32,Y0+143,15,TEXT("ТЕКУЩИЙ РЕЙС"),Teal);
            Text(X,Y0+170,34,TEXT("Пауза"),White,2);
            Text(X+362,Y0+143,15,TEXT("Esc"),Fog,1,1);
            Text(X,Y0+231,16,FString::Printf(TEXT("Слот %d   ·   День %d   ·   %s"),Slot+1,Run.Day,*Km),White);
        }
        for(int J=0;J<Rows();J++){
            FBox2D R=MenuButton(J,W,B);
            float U=R.Min.X,V=R.Min.Y,A=R.GetSize().X;
            bool Pick=J==Row;
            bool Compact=A<362||J==Rows()-1;
            TileBox(U,V,A,48,10,Pick?Orange:Well);
            Text(Compact?U+A/2:U+21,V+12,Compact?17:19,Label(J),Pick?Ink:StartPage&&J==4?Rust:White,1,Compact?.5f:0);
            if(!Compact){
                FString Shortcut=StartPage&&J==(ReadySlot()?2:1)?Cap(Key::Join):Pick?TEXT("Enter"):TEXT("");
                Text(U+A-50,V+14,16,Shortcut,Pick?Ink:Teal,1,1);
                Text(U+A-20,V+10,20,TEXT("→"),Pick?Ink:Teal,1,1);
            }
        }
        Text(34,B-42,15,Cap(Key::Help)+TEXT("   Управление")+(StartPage?TEXT("         ← →   Выбрать слот"):TEXT("")),Fog);
    }else if(Page==16||Page==17){
        const float X=W/2-390;
        auto* Net=Online();
        const bool Host=Page==16,Direct=Net->Route==URailOnline::Direct;
        Rect(0,0,W,B,Glass);Rect(X-36,Y0+78,852,573,Ink);
        Text(X,Y0+104,15,TEXT("СОВМЕСТНЫЙ РЕЙС     /     2–4 ИГРОКА"),Gold);
        Text(X,Y0+132,32,Host?TEXT("Пригласить друзей"):TEXT("Войти в рейс"),White,2);
        Rect(X+470,Y0+121,310,55,Tile);
        Text(X+625,Y0+137,18,TEXT("Ник · ")+Net->Nick+TEXT("   [N]"),Jade,1,.5f);
        const TCHAR* Tabs[]={TEXT("Прямой IP"),TEXT("Локальная сеть"),TEXT("Интернет · EOS")};
        for(int J=0;J<3;J++){
            bool Active=Net->Route==J;
            Rect(X+260*J,Y0+192,256,52,Tile);
            if(Active)Rect(X+260*J,Y0+241,256,3,Gold);
            Text(X+260*J+128,Y0+206,18,Tabs[J],Active?Gold:Fog,1,.5f);
        }
        auto Field=[&](float Y,const FString& Name,const FString& Value,bool Active){
            Rect(X,Y0+Y,508,76,Tile);Rect(X,Y0+Y,3,76,Active?Gold:Line);
            Text(X+18,Y0+Y+9,15,Name,Fog);
            Text(X+18,Y0+Y+34,23,Value+(Active&&FMath::Fmod(Time,1.f)<.55f?TEXT("|"):TEXT("")),White);
        };
        if(Host){
            Text(X,Y0+274,19,Direct?TEXT("Передай друзьям свой IPv4 и код"):TEXT("Сообщи друзьям свой ник и код"),White);
            Text(X,Y0+309,16,TEXT("Оставь поле пустым для автоматического кода"),Fog);
        }else if(Direct)Field(265,TEXT("IPv4 ведущего"),HostIP,Row==0);
        else{
            for(int J=0;J<2;J++){
                Rect(X+448*J,Y0+265,60,76,Tile);
                Text(X+448*J+30,Y0+286,24,J?TEXT("›"):TEXT("‹"),Gold,2,.5f);
            }
            Rect(X+66,Y0+265,376,76,Tile);
            Text(X+254,Y0+274,20,Net->Results.Num()?TEXT("Ведущий · ")+Net->HostAt(Net->Selected):FString(TEXT("Список рейсов")),White,2,.5f,358);
            Text(X+254,Y0+308,15,Net->Results.Num()?FString::Printf(TEXT("%d / %d     ·     Обновить список   R"),Net->Selected+1,Net->Results.Num()):FString(TEXT("Обновить список   ·   R")),Jade,1,.5f);
        }
        Text(X,Y0+346,15,Host?TEXT("Код рейса  ·  6 цифр"):TEXT("Код от ведущего  ·  6 цифр"),Fog);
        for(int J=0;J<URailOnline::CodeLength;++J){
            float U=X+J*86;
            Rect(U,Y0+370,78,76,Tile);
            bool Filled=J<Code.Len();
            Rect(U,Y0+443,78,3,Filled?Jade:((Host||!Direct||Row==1)&&J==Code.Len()?Gold:Line));
            Text(U+39,Y0+389,27,Filled?FString::Chr(Code[J]):FString(TEXT("–")),Filled?White:Fog,2,.5f);
        }
        const TCHAR* KeysPad[]={TEXT("1"),TEXT("2"),TEXT("3"),TEXT("4"),TEXT("5"),TEXT("6"),TEXT("7"),TEXT("8"),TEXT("9"),TEXT("."),TEXT("0"),TEXT("←")};
        for(int J=0;J<12;J++){
            float U=X+528+(J%3)*84,V=Y0+265+(J/3)*56;
            Rect(U,V,80,52,Tile);
            Text(U+40,V+12,21,KeysPad[J],J==11?Gold:White,1,.5f);
        }
        Text(X,Y0+463,16,!Net->Status.IsEmpty()?Net->Status:Net->Route==URailOnline::Epic?
            TEXT("Epic P2P   ·   Ведущий остаётся в игре"):TEXT("UDP 38572   ·   Код передаётся открыто"),Fog,1,0,500);
        const bool Unavailable=!Net->Available()||Net->Busy();
        Rect(X,Y0+522,780,58,Unavailable?Tile:Gold);
        Text(W/2,Y0+536,21,Net->Busy()?TEXT("Подожди…"):!Net->Available()?TEXT("Повторить попытку"):
            Host?TEXT("Открыть рейс"):!Direct&&!Net->Results.Num()?TEXT("Найти рейсы"):TEXT("Подключиться"),Unavailable?Fog:Ink,2,.5f);
        Text(X,Y0+603,16,!Host&&!Direct?TEXT("← →   Сеть       ↑ ↓   Рейс       Enter   Войти       Esc   Назад"):
            TEXT("← →   Сеть       Tab   Поле       Enter   Далее       Esc   Назад"),Fog);
        if(Net->EditingNick){
            Rect(X-10,Y0+99,800,540,Ink);
            Text(X,Y0+118,25,TEXT("Ник для рейса"),White,2);
            Text(X+780,Y0+125,17,TEXT("A–Z и 0–9  ·  до 12 символов"),Fog,1,1);
            Rect(X,Y0+169,774,62,Tile);
            Text(X+18,Y0+185,23,Net->NickDraft+TEXT("|"),Jade);
            for(int J=0;J<36;++J){
                float U=X+86*(J%9),V=Y0+250+57*(J/9);
                Rect(U,V,81,52,Tile);
                Text(U+40,V+13,20,FString::Chr(URailOnline::Letters()[J]),White,1,.5f);
            }
            for(int J=0;J<3;++J){
                Rect(X+260*J,Y0+499,254,60,J==2?Gold:Tile);
                Text(X+260*J+127,Y0+516,18,J==0?TEXT("Отмена"):J==1?TEXT("Стереть"):TEXT("Готово"),J==2?Ink:White,2,.5f);
            }
        }
    }else if(Page==12||Page==15){
        const float X=L.X,A=L.Width;
        Rect(0,0,W,B,Glass);Rect(X-38,Y0+21,A+76,678,Ink);
        Text(X,Y0+48,32,TEXT("Управление"),White,2);
        Text(X+A,Y0+63,15,TEXT("Мышь   Обзор      /      Esc   Назад"),Fog,1,1);
        for(int J=0;J<4;J++){
            float U=X+J*A/4;
            Rect(U,L.Y-49,A/4-4,40,KeyTab==J?Gold:Tile);
            Text(U+A/8,L.Y-39,17,Key::Groups[J],KeyTab==J?Ink:White,1,.5f);
        }
        for(int J=0;J<Rows();J++){
            int Id=Key::Tabs[KeyTab][J];
            float Y=L.Y+J*L.Step;
            if(J==Row){Rect(X,Y,A,34,Tile);Rect(X,Y,3,34,Gold);}
            else Rect(X,Y+34,A,1,Line);
            Text(X+19,Y+7,17,Label(J),J==Row?Gold:White);
            Text(X+A-24,Y+7,17,Cap(Id),J==Row?Gold:Jade,1,1);
        }
        Text(X,Y0+648,15,TEXT("Tab   Раздел      ↑ ↓   Выбор      Enter   Переназначить"),Fog);
        Rect(X+A-216,Y0+638,216,42,Tile);
        Text(X+A-108,Y0+650,15,TEXT("Home   Сбросить всё"),White,1,.5f);
        if(Remap>=0){
            Rect(0,0,W,B,Glass);Rect(W/2-330,B/2-102,660,204,Ink);
            Text(W/2,B/2-79,17,Key::Bindings[Remap].Name,Gold,1,.5f);
            FString Title=Conflict<0?TEXT("Нажмите новую клавишу"):Cap(Conflict)+TEXT(" — ")+Key::Bindings[Conflict].Name;
            Text(W/2,B/2-31,27,Title,White,2,.5f,620);
            Text(W/2,B/2+40,17,Conflict<0?TEXT("Esc   Отмена"):TEXT("Enter   Поменять местами          Esc   Отмена"),Fog,1,.5f);
        }
    }else if(Page!=2){
        const TCHAR* Titles[]={TEXT(""),TEXT(""),TEXT(""),TEXT("Пауза"),TEXT("Настройки"),TEXT("Сборка вагонов"),TEXT("Мебель"),TEXT("Управление составом"),TEXT("Сохранить рейс"),TEXT("Загрузить рейс"),TEXT("Склад"),TEXT("Рейс окончен"),TEXT(""),TEXT("Удалить рейс?"),TEXT("Заменить рейс?")};
        bool Main=Page==0;
        const float X=L.X,A=L.Width;
        const bool Craft=Page==5||Page==6;
        if(!Main)Rect(0,0,W,B,Craft?Color(.016f,.026f,.034f,.19f):Color(.003f,.005f,.008f,.36f));
        Rect(0,0,Main?225:435,B,Ink);
        Shade(Main?225:435,Main?510:Craft?175:492,.95f);
        Logo(X+14,Y0+48);
        Text(X+49,Y0+52,15,Main?TEXT("ГЛАВА  01     /     ПОСЛЕДНИЙ СИГНАЛ"):TEXT("ПЫЛЬНЫЙ ПЕРЕГОН"),Gold,2);
        if(Main){
            Text(X-3,Y0+93,71,TEXT("ПЫЛЬНЫЙ"),White,3);
            Text(X-3,Y0+164,71,TEXT("ПЕРЕГОН"),Gold,3);
            for(int J=0;J<3;J++)Stroke(X+318+J*13,Y0+233,X+337+J*13,Y0+185,Gold,6);
        }else Text(X-1,Y0+86,36,NewConfirm?TEXT("Начать новый рейс?"):Titles[Page],White,2);
        if(Page==3)Text(X,Y0+150,18,FString::Printf(TEXT("День %d     ·     %s     ·     %s"),Run.Day,*Clock,*Km),Jade);
        if(Page==5||Page==6||Page==7||Page==10)Text(X,Y0+153,16,FString::Printf(TEXT("Доски  %d      Металл  %d      Вода  %d      Канистры  %d"),Run.Stock[2],Run.Stock[3],Run.Stock[1],Run.Stock[4]),Jade);
        if(Craft){
            float Center=W*.73f;
            const TCHAR* Tip[]={TEXT("Открытая площадка для груза"),TEXT("Запас воды на 12 порций"),TEXT("Улучшение двигателя и усиленный ремонт"),TEXT("Освещает путь при включённом питании"),TEXT("Здесь можно отдохнуть до утра"),TEXT("Хранит доски и металл"),TEXT("Выращивайте еду из запаса воды"),TEXT("Заряжает аккумулятор на стоянке"),TEXT("Верните товарища в строй у койки")};
            Text(Center,Y0+78,31,Label(Row),White,2,.5f);
            Text(Center,Y0+127,17,Page==5?Tip[Row]:TEXT("Установка в текущем вагоне"),Fog,0,.5f);
            bool Enough=Run.Stock[2]>=Cost(Row,0)&&Run.Stock[3]>=Cost(Row,1);
            Text(Center,Y0+597,18,Enough?TEXT("Материалов хватает"):TEXT("Не хватает материалов"),Enough?Jade:Rust,1,.5f);
        }
        if(NewConfirm)Text(X,Y0+130,15,TEXT("При сохранении предыдущий рейс будет заменён."),Rust);
        if(Page==13||Page==14)Text(X,Y0+151,18,SlotText[Slot],Gold);
        if(Page==8||Page==9)Text(X,Y0+151,17,TEXT("Выберите один из пяти слотов"),Fog,0);
        for(int J=0;J<Rows();J++){
            float Y=L.Y+J*L.Step;
            bool Pick=J==Row;
            Color C=Pick?Ink:White;
            if(Pick)Rect(X,Y,A,L.Step-4,Gold);
            else if(!Main&&Page!=3)Rect(X,Y,A,L.Step-4,Tile);
            else Rect(X,Y+L.Step-3,A,1,Line);
            float Middle=Y+(L.Step-4)/2;
            if(Main||Page==3){
                if(Pick)Chevron(X+19,Middle,1,C);
                Text(X+(Pick?44:15),Middle-13,21,Label(J),C,Pick?2:1);
                if(Main&&J==4)Text(X+A-19,Middle-10,16,Cap(Key::Join),Pick?Ink:Jade,1,1);
            }else if(Craft){
                Text(X+17,Middle-11,18,Label(J),C);
                for(int N=0;N<2;N++){
                    int Need=Cost(J,N);
                    Text(X+256+N*119,Middle-10,16,Num(Need)+(N?TEXT(" мет."):TEXT(" дос.")),Pick?Ink:Run.Stock[2+N]<Need?Rust:Fog);
                }
                if(Pick)Chevron(X+A-28,Middle,1,C);
            }else if(Page==4&&J<10){
                Text(X+15,Middle-10,17,Label(J),C);
                bool Toggle=(J>0&&J<=5)||J==9;
                FString V=Toggle?(Options[J]?TEXT("Вкл"):TEXT("Выкл")):Num(Options[J]);
                if(!Toggle){
                    float Progress=FMath::Clamp(float(Options[J]-(J==0?80:J==6?60:0))/(J==0?320:J==6?50:J==7?25:100),0.f,1.f);
                    Rect(X+260,Middle-2,148,4,Pick?Color(.4f,.24f,.05f):Line);
                    Rect(X+260,Middle-2,148*Progress,4,Pick?Ink:Jade);
                }
                Text(X+A-66,Middle-10,17,V,Pick?Ink:Jade,1,.5f);
                Chevron(X+A-106,Middle,-1,C);Chevron(X+A-26,Middle,1,C);
            }else{
                Text(X+17,Middle-12,19,Label(J),C,1,0,A-68);
                if(Pick)Chevron(X+A-28,Middle,1,C);
            }
        }
        if(Main)Text(X,B-52,14,TEXT("ВЕРСИЯ  2.4.0"),Fog,1);
        else Text(X,B-61,16,Page==9?TEXT("Enter   Играть      Del   Удалить      Esc   Назад"):Page==4||Page==7?TEXT("← →   Изменить      Enter   Выбрать      Esc   Назад"):TEXT("Enter   Выбрать        Esc   Назад"),Fog);
    }else if(Panel==1){
        const TCHAR* Names[]={TEXT("Консервы"),TEXT("Вода"),TEXT("Доски"),TEXT("Металл"),TEXT("Канистры"),TEXT("Патроны"),TEXT("Батарейки")};
        const TCHAR* Notes[]={TEXT("Восстанавливают сытость и здоровье"),TEXT("Утоляет жажду и охлаждает котёл"),TEXT("Для вагонов и мебели"),TEXT("Для ремонта и сборки вагонов"),TEXT("В каждой по 25 литров топлива"),TEXT("Один патрон на выстрел"),TEXT("Для карманного фонаря")};
        Rect(0,0,480,B,Ink);
        Text(48,Y0+49,37,TEXT("Рюкзак"),White,2);
        Text(48,Y0+107,16,FString::Printf(TEXT("Заряд фонаря   %d%%"),int(Run.Charge)),Jade);
        for(int J=0;J<7;J++){
            int N=Order[J];float Y=Y0+149+J*62;
            Rect(48,Y,386,56,J==Item?Gold:Tile);
            Text(66,Y+17,17,Num(J+1),J==Item?Ink:Fog);
            Text(113,Y+15,20,Names[N],J==Item?Ink:White);
            Text(411,Y+15,20,Num(Run.Stock[N]),J==Item?Ink:Jade,2,1);
        }
        float Center=(W+480)/2;
        Text(Center,Y0+60,32,Names[Order[Item]],White,2,.5f);
        Text(Center,Y0+109,18,Notes[Order[Item]],Fog,0,.5f);
        Text(48,B-86,16,TEXT("ЛКМ   Изменить порядок"),White);
        Text(48,B-54,16,TEXT("Esc   Закрыть"),Fog);
        Text(Center,B-68,16,TEXT("Удерживайте ЛКМ, чтобы вращать предмет"),White,1,.5f);
    }else if(Panel==2){
        const float X=W/2-385;
        Rect(0,0,W,B,Glass);Rect(X-40,Y0+45,850,630,Ink);
        Text(X,Y0+86,32,TEXT("Карта маршрута"),White,2);
        Text(X+770,Y0+96,20,Km,Gold,2,1);
        const TCHAR* Names[]={TEXT("Город"),TEXT("Северная"),TEXT("Тоннель"),TEXT("Озеро"),TEXT("Вокзал"),TEXT("Мост"),TEXT("Бункер"),TEXT("Затопленная деревня"),TEXT("Больница"),TEXT("Лёд"),TEXT("Блокпост"),TEXT("Нефтебаза")};
        int Places[]={144,404,793,967,1040,1196,1440,1696,1960,2140,2424,3320};
        int J=0;
        for(int K=int(Run.Train/4560);K<int(Run.Train/4560)+3&&J<8;K++)for(int N=0;N<12&&J<8;N++){
            if(N==1&&K)continue;
            int D=Places[N]+K*4560-int(Run.Train);if(D<-45)continue;
            float Y=Y0+176+J*52;
            if(J<7)Rect(X+10,Y+10,2,52,Fog);
            Rect(X+4,Y+5,14,14,J?Jade:Gold);
            Text(X+56,Y,20,Names[N],J?White:Gold);
            Text(X+770,Y,19,FString::Printf(TEXT("%+d м"),D),J?Fog:Gold,1,1);
            Rect(X+56,Y+37,714,1,Line);J++;
        }
        Text(X,Y0+612,16,TEXT("Esc   Вернуться в рейс"),Fog);
    }else{
        if(TouchUI){
            const float Left=50,Right=W-50;
            Rect(Left,24,237,114,Glass);
            Text(Left+12,32,18,Clock+TEXT("   ·   ")+Km,White,2,0,213);
            auto Bar=[&](float Y,const TCHAR* Caption,float V,Color C){
                Text(Left+12,Y,15,Caption,White);
                Rect(Left+95,Y+6,91,6,Line);
                Rect(Left+95,Y+6,.91f*FMath::Clamp(V,0.f,100.f),6,C);
                Text(Left+225,Y,15,Num(FMath::CeilToInt(V)),C,2,1);
            };
            Bar(62,TEXT("Здоровье"),Run.Health,Rust);Bar(86,TEXT("Сытость"),Run.Food,Gold);Bar(110,TEXT("Вода"),Run.Water,Blue);
            Rect(Right-222,24,222,92,Glass);
            Text(Right-207,34,25,Aboard?Num(int(Speed*3.6f))+TEXT(" км/ч"):TEXT("Патроны   ")+Num(Run.Stock[5]),White,2,0,191);
            Text(Right-207,75,18,Aboard?(Run.Motor==2?TEXT("Заряд   ")+Num(int(Run.Battery))+TEXT("%"):TEXT("Топливо   ")+Num(int(Run.Fuel))+TEXT(" л")):TEXT("Фонарь   ")+Num(int(Run.Charge))+TEXT("%"),Gold,1,0,191);
            if(Aboard){
                Rect(Right-222,119,222,41,Glass);
                Text(Right-207,128,17,(Run.Reverse?TEXT("Назад   ·   "):TEXT("Состав   ·   "))+Num(int(Run.Condition))+TEXT("%"),Jade);
            }else{
                Stroke(W/2-9,B/2,W/2+9,B/2,White,2);Stroke(W/2,B/2-9,W/2,B/2+9,White,2);
            }
            if(Linked){Rect(Left,142,237,36,Glass);Text(Left+12,149,17,TEXT("Рейс    ")+Online()->ActiveCode,Gold);}
            if(Run.Stage==1||Run.Stage==2)Prompt(101,Run.Stage==1?FString::Printf(TEXT("Северная   ·   %d м"),FMath::Abs(int(Village-Run.Train))):FString(TEXT("Диктофон на площади у школы")),Gold);
            if(!Hint.IsEmpty()&&!Aboard)Prompt(B-163,Hint,Jade);
            if(MessageTime>0)Prompt(B-218,Message,Gold);
            return;
        }
        // Keep the centre clear for signals, the cab mirrors and the sights.
        const float Bottom=B-24;
        Rect(24,22,247,62,Glass);
        Text(40,31,15,TEXT("ДЕНЬ  ")+Num(Run.Day),Gold,2);
        Text(40,53,18,Clock,White,2);
        Rect(131,34,1,38,Line);
        Text(148,31,14,TEXT("ПРОЙДЕНО"),Fog);
        Text(148,53,18,Km,White,2,0,114);
        if(Run.Stage==1||Run.Stage==2){
            Rect(24,92,336,43,Glass);Rect(24,92,3,43,Gold);
            Text(40,103,17,Run.Stage==1?FString::Printf(TEXT("Северная   ·   %d м"),FMath::Abs(int(Village-Run.Train))):FString(TEXT("Диктофон на площади у школы")),White);
        }
        if(Linked){
            if(URailOnline::ValidCode(Online()->ActiveCode)){
                Rect(24,181,300,42,Glass);
                Text(40,192,16,TEXT("Код рейса"),White);
                Text(306,188,22,Online()->ActiveCode,Gold,2,1);
            }
            Rect(24,143,300,35,Glass);
            Text(40,151,15,Cap(Key::Voice)+(Speaking?TEXT("   В эфире       "):TEXT("   Голос       "))+Cap(Key::Leave)+TEXT("   Выйти"),Speaking?Jade:White,1,0,270);
        }
        if(!Aboard){
            for(float D:{-1.f,1.f}){
                Rect(W/2+(D<0?-10:4),B/2-1,6,2,White);
                Rect(W/2-1,B/2+(D<0?-10:4),2,6,White);
            }
            Rect(W-229,22,205,62,Glass);
            for(int J=0;J<3;J++){
                Rect(W-212+J*8,49,5,16,Gold);Rect(W-211+J*8,44,3,5,Gold);
            }
            Text(W-178,36,26,Num(Run.Stock[5]),White,2,0,61);
            Rect(W-107,33,1,39,Line);
            Text(W-92,31,13,TEXT("Фонарь"),Lamp?Gold:Fog);
            Text(W-92,52,16,Num(int(Run.Charge))+TEXT("%"),White);
        }
        Rect(24,Bottom-115,244,115,Glass);
        auto Gauge=[&](float Y,const FString& Title,float Value,Color Tint){
            Rect(40,Y+5,6,10,Tint);
            Text(55,Y,15,Title,White);
            Rect(137,Y+7,78,5,Line);Rect(137,Y+7,.78f*FMath::Clamp(Value,0.f,100.f),5,Tint);
            Text(253,Y,15,Num(FMath::CeilToInt(Value)),Value<20?Rust:White,1,1);
        };
        Gauge(Bottom-101,TEXT("Здоровье"),Run.Health,Rust);
        Gauge(Bottom-67,TEXT("Сытость"),Run.Food,Gold);
        Gauge(Bottom-33,TEXT("Вода"),Run.Water,Blue);
        if(Aboard){
            float X=W-337,Y=Bottom-146;
            Rect(X,Y,313,146,Glass);
            for(int J=0;J<=36;J++){
                float A=(150+J*6.66f)*PI/180,DX=FMath::Cos(A),DY=FMath::Sin(A);
                float Radius=J%6?51:45;
                Stroke(X+75+Radius*DX,Y+81+Radius*DY,X+75+58*DX,Y+81+58*DY,
                    J<=Speed*3.6f/4?Gold:Fog,J%6?1.5f:3.f);
            }
            Text(X+75,Y+52,36,Num(int(Speed*3.6f)),White,2,.5f);
            Text(X+75,Y+95,13,Run.Reverse?TEXT("НАЗАД"):TEXT("КМ/Ч"),Gold,2,.5f);
            Text(X+151,Y+17,14,Run.Motor==2?TEXT("ЗАРЯД"):TEXT("ТОПЛИВО"),Fog);
            Text(X+295,Y+15,17,Run.Motor==2?FString::Printf(TEXT("%.1f %%"),Run.Battery):FString::Printf(TEXT("%.1f л"),Run.Fuel),(Run.Motor==2?Run.Battery:Run.Fuel)<10?Rust:Gold,2,1,85);
            Rect(X+151,Y+44,144,5,Line);Rect(X+151,Y+44,144*FMath::Clamp((Run.Motor==2?Run.Battery:Run.Fuel)/100,0.f,1.f),5,Gold);
            Text(X+151,Y+65,15,TEXT("Состав"),White);
            Text(X+295,Y+65,16,Num(int(Run.Condition))+TEXT("%"),Run.Condition<35?Rust:Jade,1,1);
            Text(X+151,Y+92,15,Run.Motor==2?TEXT("Электровоз"):Run.Motor?TEXT("Тепловоз"):TEXT("Паровоз"),White);
            Text(X+295,Y+92,16,Num(int(Run.Battery))+TEXT("%"),Jade,1,1);
            Text(X+151,Y+118,14,TEXT("Вагонов   ")+Num(Run.Cars.Num()),Fog);
        }
        if(Options[9]){
            if(Run.Food<45||Run.Water<45){
                Rect(24,Bottom-155,244,36,Glass);
                Text(37,Bottom-147,15,Cap(Key::Eat)+TEXT("  Еда ×")+Num(Run.Stock[0])+TEXT("     ")+Cap(Key::Drink)+TEXT("  Вода ×")+Num(Run.Stock[1]),White,1,0,216);
            }
            if(!Hint.IsEmpty()&&!Aboard)Prompt(B-156,Cap(Key::Use)+TEXT("    ")+Hint,Jade);
            struct FTip{FString K,T;};
            TArray<FTip> Tips;
            auto Tip=[&](int Id,const TCHAR* Caption){Tips.Add({Cap(Id),Caption});};
            if(Aboard){
                Tip(Key::Forward,TEXT("Тяга"));Tip(Key::Back,TEXT("Тормоз"));Tip(Key::Use,TEXT("Выйти"));
                if(Speed<.1f&&!Guest)Tip(Key::Manage,TEXT("Состав"));else Tip(Key::View,TEXT("Камера"));
            }else if(CarAt()>=0){
                const auto& Car=Run.Cars[CarAt()];
                if(Car.HasDoors())Tip(Key::Door,TEXT("Дверь"));
                Tip(Key::Furniture,TEXT("Мебель"));
                if(Car.Covered())Tip(Key::Roof,TEXT("Крыша"));
                Tip(Key::Paint,TEXT("Цвет"));
            }else{
                Tip(Key::Bag,TEXT("Рюкзак"));Tip(Key::Map,TEXT("Карта"));Tip(Key::Torch,TEXT("Фонарь"));
                if(GapToTrain()<6&&Speed<.1f&&!Guest)Tip(Key::Build,TEXT("Верстак"));
            }
            Tip(Key::Help,TEXT("Клавиши"));Tips.Add({TEXT("Esc"),TEXT("Меню")});
            auto TipWidth=[&](const FTip& T){return FMath::Max(25.f,Len(T.K,14)+14)+Len(T.T,15)+24;};
            float Total=12;
            for(const auto& T:Tips)Total+=TipWidth(T);
            while(Total>W-(Aboard?606:560)&&Tips.Num()>2){Total-=TipWidth(Tips[Tips.Num()-3]);Tips.RemoveAt(Tips.Num()-3);}
            float X=(W-Total)/2-(Aboard?34:0);
            Rect(X,Bottom-45,Total,45,Glass);X+=14;
            for(const auto& T:Tips){
                float Size=Chip(X,Bottom-34,T.K,White);
                Text(X+Size+7,Bottom-33,15,T.T,White);
                X+=TipWidth(T);
            }
        }
    }
    if(MessageTime>0)Prompt(Page==2?B-212:B-117,Message,Gold);
}
