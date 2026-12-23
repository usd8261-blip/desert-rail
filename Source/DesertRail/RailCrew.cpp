#include "RailMode.h"
#include "RailOnline.h"
#include "RailSession.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "Kismet/GameplayStatics.h"
#include "HAL/PlatformApplicationMisc.h"
#include "SocketSubsystem.h"
#include "Interfaces/IPv4/IPv4Address.h"

void ARailEngine::Identify_Implementation(const FString& Nick,const FString& PublicId,int32 Job)
{
    FGuid Key;
    if(Nick.IsEmpty()||Nick.Len()>12||!FGuid::ParseExact(PublicId,EGuidFormats::Digits,Key))return;
    for(TCHAR C:Nick)if(!FChar::IsAlnum(C))return;
    if(Seat<0){
        int Used=0;
        for(TActorIterator<ARailEngine> It(GetWorld());It;++It)if(It->Seat>=0)Used|=1<<It->Seat;
        for(int J=0;J<4;J++)if(!(Used&(1<<J))){Seat=J;break;}
        CrewId=PublicId;CrewNick=Nick;
    }
    Profession=FMath::Clamp(Job,0,3);
}
void ARailEngine::Signal_Implementation(int32 Kind,int32 Arg,const FString& Line,FVector Point)
{
    auto* Host=Cast<ARailEngine>(UGameplayStatics::GetPlayerPawn(this,0));
    if(!Host||!Host->Core||Seat<0||Line.Len()>80||Point.ContainsNaN())return;
    FRailSession& S=*Host->Core;
    if(Kind==4){
        if(!Unconscious&&S.Has(8)){
            Unconscious=true;
            Relay(0,0,TEXT("Нужна помощь в медвагоне!"),FVector::ZeroVector);
        }
        return;
    }
    float& Cooldown=Kind==3?LastBreak:SignalAt;
    if(Kind<0||Kind>3||S.Time<Cooldown)return;
    Cooldown=S.Time+(Kind==3?.06f:.32f);
    if(Kind==0){
        if(Line.IsEmpty())return;
        for(TCHAR C:Line)if(!FChar::IsAlnum(C)&&!(C>=0x400&&C<=0x4ff)&&!FCString::Strchr(TEXT(" .,!?-+"),C))return;
    }else if(Unconscious)return;
    if(Kind==1&&(Arg<1||Arg>6))return;
    if(Kind>=2){
        if(FVector::DistSquared(CrewPos,Point)>145*145)return;
        if(Kind==3){
            if(!InCab&&FVector::DistSquared(CrewPos,Point)<68*68)S.HitHouse(Arg,Point);
            return;
        }
        if(Arg>=0){
            if(Arg>0&&!S.Run.Cars.IsValidIndex(Arg-1))return;
            float D=Arg==0?S.Run.Train:S.Centre(Arg-1);
            Point=S.LocalTrain(Point,D);
            if(Point.GetAbsMax()>14)return;
        }
    }
    Relay(Kind,Arg,Kind?FString():Line,Point);
}
void ARailEngine::Relay_Implementation(int32 Kind,int32 Arg,const FString& Line,FVector Point)
{
    auto* Local=Cast<ARailEngine>(UGameplayStatics::GetPlayerPawn(this,0));
    if(!Local||!Local->Core)return;
    auto& S=*Local->Core;
    if(Kind==0)S.ChatLine(CrewNick+TEXT("   /   ")+Line);
    if(Kind==1){Gesture=Arg;GestureEnd=S.Time+2.6f;}
    if(Kind==2)S.Pins.Add(CrewId,{CrewNick,Point,S.Time+20,Arg});
    if(S.Sandbox)UE_LOG(LogTemp,Display,TEXT("CREW_TEST relay=%d remote=%d"),Kind,int(Local!=this));
}
void ARailEngine::FirstAid_Implementation(int32 Hp,int32 Car)
{
    if(!Core)return;
    auto& S=*Core;
    if(Hp<0){
        if(S.Down)return;
        S.Run.Health+=Hp;
        if(S.VoiceDelay<=0){S.Audio(TEXT("zombie-hit"));S.VoiceDelay=60;}
        return;
    }
    S.Down=false;S.Run.Health=Hp;S.Jump=0;S.Aboard=S.Riding=false;
    S.Run.Water=FMath::Max(30.f,S.Run.Water);S.Run.Food=FMath::Max(30.f,S.Run.Food);
    const float D=S.Centre(Car);
    float Side=1;
    for(TActorIterator<ARailEngine> It(GetWorld());It;++It)if(*It!=this&&!It->Unconscious&&
        FVector::Dist2D(It->CrewPos,S.OnTrain(D,2.1f,0,S.Deck))<1.6f)Side=-1;
    S.Player=S.OnTrain(D,Side*2.1f,0,S.Deck);
    S.Yaw=S.Heading(D)+(Side>0?180.f:0.f);S.Pitch=-5;S.CrewMenu=0;
    S.Menu(2);S.Say(TEXT("Вас спасли в медвагоне"));
    if(S.Sandbox)UE_LOG(LogTemp,Display,TEXT("CREW_TEST revived hp=%d"),Hp);
}
void FRailSession::ChatLine(const FString& Value)
{
    if(Log.Num()>=24)Log.RemoveAt(0);
    Log.Add({Value,Time+9});
}
void FRailSession::Ping()
{
    auto Wall=TraceSurface(Eye,Camera.Vector(),120);
    if(Wall.Normal.IsNearlyZero()){Say(TEXT("Наведитесь на объект"));return;}
    int Car=-1;
    if(Wall.Body==0)Car=0;
    else if(Wall.Body>0)for(int J=0;J<Run.Cars.Num();J++)if(Run.Cars[J].VisualId==Wall.Body)Car=J+1;
    Owner->Signal(2,Car,TEXT(""),Wall.At);
}
static const TCHAR* Jobs[]={TEXT("Машинист"),TEXT("Врач"),TEXT("Механик"),TEXT("Охотник")};
static const TCHAR* Benefits[]={TEXT("Разгон быстрее на 18%"),TEXT("Возвращает 100 здоровья вместо 60"),TEXT("Ремонт восстанавливает ещё 20%"),TEXT("Быстрее готов к следующему выстрелу")};
static const TCHAR* Signs[]={TEXT("Привет"),TEXT("Стоп"),TEXT("Вперёд"),TEXT("Сюда"),TEXT("Сдаюсь"),TEXT("Победа")};
static const TCHAR* Alphabet(bool Cyrillic)
{
    return Cyrillic?TEXT("АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ0123456789.,!?-"):TEXT("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!?-+");
}
TArray<FRailSession::FCrewButton> FRailSession::CrewButtons(float W,float H)const
{
    TArray<FCrewButton> Out;
    auto* Net=Online();
    auto Add=[&](int Id,float X,float Y,float A,float B,FString T){
        FVector2D P((W-820)/2+X,(H-600)/2+Y);
        Out.Add({FBox2D(P,P+FVector2D(A,B)),T,Id});
    };
    if(!CrewMenu){
        if(TouchUI&&Page==2&&!Down)return Out;
        if((Page==2&&!Panel&&Cut<=0)||Page==16||Page==0||Page==17)
            Add(1,W/2+207,Page==2&&Aboard?H/2-233:H/2+243,183,45,Down?TEXT("Выйти из рейса"):TouchUI?FString(TEXT("Экипаж")):Cap(RailKey::Crew)+TEXT("   Экипаж"));
        return Out;
    }
    Add(9,726,20,68,46,TEXT("×"));
    if(CrewMenu==2){
        for(int J=0;J<6;J++){
            float A=(J-1.5f)*PI/3;
            Add(20+J,331+225*FMath::Cos(A),274+196*FMath::Sin(A),158,61,FString::FromInt(J+1)+TEXT("  ")+Signs[J]);
        }
    }else if(CrewMenu==3){
        const TCHAR* Alpha=Alphabet(Russian);
        for(int J=0;Alpha[J];J++)Add(100+J,30+64*(J%12),292+54*(J/12),58,49,FString::Chr(Alpha[J]));
        Add(31,30,516,114,54,Russian?TEXT("A / Я"):TEXT("Я / A"));
        Add(32,150,516,154,54,TEXT("Пробел"));Add(33,310,516,127,54,TEXT("Стереть"));
        Add(34,443,516,347,54,TEXT("Отправить"));
    }else if(CrewMenu==4){
        int Count=0;
        if(Linked)for(TActorIterator<ARailEngine> It(Owner->GetWorld());It;++It){
            if(*It==Owner||It->Seat<0)continue;
            FString User=It->CrewId+TEXT("|")+It->CrewNick;
            Add(40+It->Seat,30,91+Count++*54,370,48,It->CrewNick+(Net->Friends.Contains(User)?TEXT("    ✓"):TEXT("    + В друзья")));
        }
        if(Linked&&!Guest)Add(45,30,286,370,54,TEXT("Скопировать приглашение"));
        if(Page==0)Add(46,30,286,370,54,TEXT("Принять из буфера обмена"));
        for(int I=0;I<Net->Friends.Num()&&I<8;I++){
            FString Id,Name;Net->Friends[I].Split(TEXT("|"),&Id,&Name);
            Add(50+I,422,91+I*54,298,48,Name);
            Add(60+I,726,91+I*54,64,48,TEXT("−"));
        }
        Add(8,30,521,182,50,TEXT("Назад"));
    }else{
        for(int J=0;J<4;J++)Add(10+J,30+J*192,91,184,59,Jobs[J]);
        Add(0,30,158,760,40,Benefits[Net->Job]);
        if(!Guest&&!Linked&&Page!=0&&Page!=17){
            const TCHAR* Motors[]={TEXT("Паровоз"),TEXT("Тепловоз"),TEXT("Электровоз")};
            const TCHAR* Threat[]={TEXT("Спокойно"),TEXT("Обычно"),TEXT("Орда")};
            const TCHAR* WeatherNames[]={TEXT("Меняется"),TEXT("Ясно"),TEXT("Ненастье")};
            const TCHAR* Rates[]={TEXT("Долгий"),TEXT("Обычный"),TEXT("Короткий")};
            Add(14,30,222,372,60,FString(TEXT("Тяга   /   "))+Motors[Run.Motor]);
            Add(15,418,222,372,60,FString(TEXT("Угроза   /   "))+Threat[Run.Danger]);
            Add(16,30,291,372,60,FString(TEXT("Погода   /   "))+WeatherNames[Run.SkyMode]);
            Add(17,418,291,372,60,FString(TEXT("День   /   "))+Rates[Run.DayRate]);
            Add(0,30,362,760,42,TEXT("Смена локомотива доступна на стоянке"));
        }
        if(Linked){
            Add(2,30,226,240,64,Cap(RailKey::Emote)+TEXT("   Жесты"));
            Add(3,289,226,240,64,Cap(RailKey::Chat)+TEXT("   Чат"));
            Add(5,549,226,240,64,Cap(RailKey::Mark)+TEXT("   Метка"));
            int N=0;
            for(TActorIterator<ARailEngine> It(Owner->GetWorld());It;++It)if(It->Seat>=0){
                Add(0,30+388*(N%2),312+54*(N/2),372,50,It->CrewNick+TEXT("  /  ")+(It->Unconscious?TEXT("Ждёт помощи"):Jobs[It->Profession]));N++;
            }
        }
        if(Page==0&&!Net->LastCode.IsEmpty())Add(6,30,226,760,60,TEXT("Вернуться в последний рейс"));
        Add(4,30,477,372,61,TEXT("Друзья и приглашения"));
        Add(9,418,477,372,61,TEXT("Готово"));
    }
    return Out;
}
void FRailSession::CrewInputAction(int B)
{
    auto* Net=Online();
    SocialNote.Reset();
    if(B==1&&Down){Disconnect();return;}
    if(B==9){CrewMenu=0;return;}
    if(B==8){CrewMenu=1;return;}
    if(B>0&&B<=4){CrewMenu=B;return;}
    if(B==5){CrewMenu=0;Ping();return;}
    if(B>=10&&B<14){
        Net->Job=B-10;Net->ProfileSave();
        if(Linked)Owner->Identify(Net->Nick,Net->PublicId,Net->Job);
        return;
    }
    if(B==14){
        if(Speed>.01f)SocialNote=TEXT("Сначала остановите поезд");
        else Run.Motor=(Run.Motor+1)%3;
    }
    if(B==15)Run.Danger=(Run.Danger+1)%3;
    if(B==16)Run.SkyMode=(Run.SkyMode+1)%3;
    if(B==17)Run.DayRate=(Run.DayRate+1)%3;
    if(B>=20&&B<26){
        Owner->Signal(1,B-19,TEXT(""),FVector::ZeroVector);
        Say(Signs[B-20],1.2f);CrewMenu=0;
    }
    if(B==31)Russian=!Russian;
    if(B==32&&Draft.Len()<80)Draft+=TEXT(" ");
    if(B==33&&!Draft.IsEmpty())Draft.LeftChopInline(1);
    if(B==34){
        Draft.TrimStartAndEndInline();
        if(!Draft.IsEmpty())Owner->Signal(0,0,Draft,FVector::ZeroVector);
        Draft.Reset();CrewMenu=0;
    }
    if(B>=100&&Draft.Len()<80&&B-100<FCString::Strlen(Alphabet(Russian)))Draft.AppendChar(Alphabet(Russian)[B-100]);
    if(B>=40&&B<44){
        for(TActorIterator<ARailEngine> It(Owner->GetWorld());It;++It)if(It->Seat==B-40){
            FString Value=It->CrewId+TEXT("|")+It->CrewNick;
            if(Net->Friends.Num()<8){Net->Friends.AddUnique(Value);Net->ProfileSave();}
            else SocialNote=TEXT("В списке уже восемь друзей");
        }
    }
    if(B>=60&&B<68&&Net->Friends.IsValidIndex(B-60)){
        Net->Friends.RemoveAt(B-60);Net->ProfileSave();
    }
    if(B>=50&&B<58&&Net->Friends.IsValidIndex(B-50)){
        if(Linked&&!Guest)B=45;
        else if(Page==0){
            FString Id,Name;Net->Friends[B-50].Split(TEXT("|"),&Id,&Name);
            CrewMenu=0;Menu(17);Code.Reset();Net->Choose(URailOnline::Epic,false);
            if(Net->Busy())Net->FriendTarget=Id;
            return;
        }
    }
    if(B==45){
        FString Target=Net->PublicId;
        if(Net->Route==URailOnline::Direct){
            bool Any=false;
            auto Address=ISocketSubsystem::Get(PLATFORM_SOCKETSUBSYSTEM)->GetLocalHostAddr(*GLog,Any);
            if(!Address->IsValid()){SocialNote=TEXT("Нет адреса сети");return;}
            Target=Address->ToString(false);
        }
        FString Token=FString::Printf(TEXT("DR2/%d/%s/%s"),int(Net->Route),*Target,*Net->ActiveCode);
        FPlatformApplicationMisc::ClipboardCopy(*Token);
        SocialNote=TEXT("Скопировано. Отправьте другу лично, внутри код входа");
    }
    if((B==6||B==46)&&Page==0&&!Net->Busy()){
        auto Route=Net->LastRoute;
        FString Target=Route==URailOnline::Direct?Net->LastIP:Net->LastRoom;
        FString Pin=Net->LastCode;
        if(B==46){
            FString Token;FPlatformApplicationMisc::ClipboardPaste(Token);
            TArray<FString> Parts;Token.TrimStartAndEnd().ParseIntoArray(Parts,TEXT("/"),false);
            if(Parts.Num()!=4||Parts[0]!=TEXT("DR2")||Parts[1].Len()!=1||!Parts[1].IsNumeric()||FCString::Atoi(*Parts[1])>2){
                SocialNote=TEXT("Скопируйте приглашение целиком");return;
            }
            Route=URailOnline::ERoute(FCString::Atoi(*Parts[1]));Target=Parts[2];Pin=Parts[3];
        }
        FGuid Key;FIPv4Address IPv4;
        if(!URailOnline::ValidCode(Pin)||!(Route==URailOnline::Direct?FIPv4Address::Parse(Target,IPv4):FGuid::ParseExact(Target,EGuidFormats::Digits,Key))){
            SocialNote=TEXT("Проверьте адрес и код рейса");return;
        }
        CrewMenu=0;Menu(17);Code=Pin;Row=1;
        if(Route==URailOnline::Direct){HostIP=Target;Connect();}
        else{Net->Choose(Route,false);if(Net->Busy())Net->JoinTarget=Target;}
    }
}
bool FRailSession::CrewInput(const FRailInput& I)
{
    if(!(Page==0||Page==2||Page==16||Page==17)||Panel||Cut>0||Online()->EditingNick){CrewMenu=0;return false;}
    FRailLayout Layout(I.W,I.H,Page);
    if(CrewMenu){CursorX=I.X;CursorY=I.Y;}
    for(int K:I.Press){
        if(!K)break;
        if(K==1&&(CrewMenu||Page!=2||Down||PLATFORM_ANDROID)){
            auto Buttons=CrewButtons(Layout.W,Layout.H);
            for(const auto& Btn:Buttons)if(Btn.Rect.IsInside({I.X/Layout.Scale,I.Y/Layout.Scale})){
                CrewInputAction(Btn.Id);return true;
            }
        }
        if(Down){if(K==27||K==Keys[RailKey::Leave])Disconnect();return true;}
        if(CrewMenu&&K==27){CrewMenu=0;return true;}
        if(CrewMenu==3){
            if(K==13){CrewInputAction(34);return true;}
            if(K==8)CrewInputAction(33);
            if(K==32)CrewInputAction(32);
            if(K==9)Russian=!Russian;
            if(Draft.Len()<80&&K>=48&&K<=57)Draft.AppendChar(TCHAR(K));
            if(Draft.Len()<80&&K>=65&&K<=90)Draft.AppendChar(Russian?TEXT("ФИСВУАПРШОЛДЬТЩЗЙКЫЕГМЦЧНЯ")[K-65]:TCHAR(K));
            continue;
        }
        if(CrewMenu==2&&K>=49&&K<=54){CrewInputAction(20+K-49);return true;}
        if(K==Keys[RailKey::Crew]&&(!Online()->Busy()||Page==2)){
            CrewInputAction(CrewMenu?9:1);return true;
        }
        if(!CrewMenu&&Linked&&Page==2){
            if(K==Keys[RailKey::Emote]){CrewInputAction(2);return true;}
            if(K==Keys[RailKey::Chat]){CrewInputAction(3);return true;}
            if(K==Keys[RailKey::Mark]){Ping();return true;}
        }
    }
    return CrewMenu||Down;
}
