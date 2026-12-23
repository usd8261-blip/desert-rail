#include "RailOnline.h"
void RailDeviceLogin(URailOnline* Online,bool Host);
#include "OnlineSubsystem.h"
#include "Engine/Engine.h"
#include "Engine/World.h"
#include "Interfaces/IPv4/IPv4Address.h"
#if PLATFORM_ANDROID
#include "IEOSSDKManager.h"
#endif

namespace {
const FName RailBuild(TEXT("RAILBUILD")),RailNick(TEXT("RAILNICK"));
const FString RailProtocol(TEXT("DesertRail-UE427-2"));
bool ValidNick(const FString& Value){
    if(Value.IsEmpty()||Value.Len()>12)return false;
    for(TCHAR C:Value)if(!FChar::IsAlnum(C))return false;
    return true;
}
}

void URailOnline::Initialize(FSubsystemCollectionBase& Collection)
{
    Super::Initialize(Collection);
    GConfig->GetString(TEXT("RailProfile"),TEXT("PublicId"),PublicId,GGameUserSettingsIni);
    if(PublicId.Len()!=32)PublicId=FGuid::NewGuid().ToString();
    GConfig->GetArray(TEXT("RailProfile"),TEXT("CrewFriends"),Friends,GGameUserSettingsIni);
    GConfig->GetInt(TEXT("RailProfile"),TEXT("Profession"),Job,GGameUserSettingsIni);
    Job=FMath::Clamp(Job,0,3);
    ProfileSave();
    GConfig->GetString(TEXT("RailProfile"),TEXT("Nick"),Nick,GGameUserSettingsIni);
    if(!ValidNick(Nick))Nick=FString::Printf(TEXT("DRIVER%d"),FMath::RandRange(1000,9999));
    GConfig->SetString(TEXT("RailProfile"),TEXT("Nick"),*Nick,GGameUserSettingsIni);
#if PLATFORM_ANDROID
    auto* Manager=IEOSSDKManager::Get();
    UE_LOG(LogTemp,Display,TEXT("RAIL_ANDROID_EOS initialized=%d"),int(Manager&&Manager->IsInitialized()));
#endif
    GEngine->OnNetworkFailure().AddUObject(this,&URailOnline::Failed);
    GEngine->OnTravelFailure().AddUObject(this,&URailOnline::TravelFailed);
}
void URailOnline::Deinitialize()
{
    GEngine->OnNetworkFailure().RemoveAll(this);
    GEngine->OnTravelFailure().RemoveAll(this);
    Leave();
    ClearCallbacks();
    Sessions.Reset();Identity.Reset();
    Super::Deinitialize();
}
void URailOnline::ProfileSave()
{
    GConfig->SetString(TEXT("RailProfile"),TEXT("PublicId"),*PublicId,GGameUserSettingsIni);
    GConfig->SetArray(TEXT("RailProfile"),TEXT("CrewFriends"),Friends,GGameUserSettingsIni);
    GConfig->SetInt(TEXT("RailProfile"),TEXT("Profession"),Job,GGameUserSettingsIni);
    GConfig->Flush(false,GGameUserSettingsIni);
}
FString URailOnline::RoomId(int Index)const
{
    FString Id;
    if(Results.IsValidIndex(Index))Results[Index].Session.SessionSettings.Get(FName(TEXT("RAILGUID")),Id);
    return Id;
}
void URailOnline::Failed(UWorld* World,UNetDriver* Driver,ENetworkFailure::Type Kind,const FString& Error)
{
    if(World&&World!=GetWorld())return;
    if(!Travelling&&(!World||World->GetNetMode()!=NM_Client))return;
    Failure=Error.Contains(TEXT("Invalid session code"))?TEXT("Неверный код рейса"):
        Error.Contains(TEXT("Server full"))?TEXT("Рейс заполнен"):TEXT("Связь с ведущим потеряна");
    Leave();
}
void URailOnline::TravelFailed(UWorld* World,ETravelFailure::Type Kind,const FString& Error)
{
    if(!Travelling||(World&&World!=GetWorld()))return;
    Failure=TEXT("Не удалось войти в рейс");
    Leave();
}
void URailOnline::ClearCallbacks()
{
    if(Sessions){
        Sessions->ClearOnFindSessionsCompleteDelegate_Handle(FindHandle);
        Sessions->ClearOnCreateSessionCompleteDelegate_Handle(CreateHandle);
        Sessions->ClearOnJoinSessionCompleteDelegate_Handle(JoinHandle);
    }
}
void URailOnline::Leave()
{
    JoinTarget.Reset();FriendTarget.Reset();
    Cancelled=true;
    EditingNick=false;
    ReadyToHost=Travelling=false;
    ActiveCode.Reset();Address.Reset();Results.Reset();Status.Reset();
    if(Pending==Finding&&Sessions&&Route==Local){
        ClearCallbacks();
        Sessions->CancelFindSessions();
        Pending=Idle;
    }
    if(Pending==Idle&&Sessions&&Sessions->GetNamedSession(NAME_GameSession))
        Sessions->DestroySession(NAME_GameSession);
}
bool URailOnline::Finish(EAction Task,bool Success)
{
    if(Pending!=Task)return false;
    ClearCallbacks();
    Pending=Idle;
    if(Cancelled){Leave();return false;}
    if(!Success){
        if(Task==Creating||Task==Joining)Leave();
        Status=Task==SigningIn?TEXT("Не удалось войти по устройству"):
            Task==Finding?TEXT("Ошибка поиска. Попробуй ещё раз"):
            Task==Creating?TEXT("Не удалось создать комнату"):TEXT("Комната недоступна. Обнови список");
        return false;
    }
    Status.Reset();
    return true;
}
bool URailOnline::Available()const
{
    return Route==Direct||(Sessions&&(Route==Local||(Identity&&Identity->GetLoginStatus(0)==ELoginStatus::LoggedIn)));
}
void URailOnline::Choose(ERoute NewRoute,bool Host)
{
    if(Busy())return;
    FriendTarget.Reset();JoinTarget.Reset();
    Route=NewRoute;
    Results.Reset();Selected=0;Status.Reset();ActiveCode.Reset();
    Sessions.Reset();Identity.Reset();Cancelled=false;
    if(Route==Direct)return;
    auto* Service=Route==Local?IOnlineSubsystem::Get(FName(TEXT("NULL"))):IOnlineSubsystem::Get();
    if(Route==Epic&&(!Service||Service->GetSubsystemName()!=FName(TEXT("EOS")))){
        Status=TEXT("Epic не настроен для этой сборки");return;
    }
    if(Service)Sessions=Service->GetSessionInterface();
    if(!Sessions){Status=TEXT("Сетевая служба недоступна");return;}
    if(Route==Epic){
        Identity=Service->GetIdentityInterface();
        if(!Identity){Status=TEXT("Вход в Epic недоступен");return;}
        if(!Available()){
            Pending=SigningIn;Status=TEXT("Вход по устройству…");
            RailDeviceLogin(this,Host);
            return;
        }
    }
    if(!Host)Search();
}
FString URailOnline::HostAt(int Index)const
{
    FString Name;
    if(Results.IsValidIndex(Index))Results[Index].Session.SessionSettings.Get(RailNick,Name);
    return Name;
}
void URailOnline::Search()
{
    if(Busy()||Route==Direct||!Available())return;
    Selected=0;Results.Reset();Cancelled=false;
    Pending=Finding;Status=TEXT("Ищем открытые рейсы…");
    Query=MakeShared<FOnlineSessionSearch>();
    Query->bIsLanQuery=Route==Local;
    Query->MaxSearchResults=50;
    Query->TimeoutInSeconds=10;
    Query->QuerySettings.Set(RailBuild,RailProtocol,EOnlineComparisonOp::Equals);
    if(Route==Epic)Query->QuerySettings.Set(SEARCH_LOBBIES,true,EOnlineComparisonOp::Equals);
    FindHandle=Sessions->AddOnFindSessionsCompleteDelegate_Handle(FOnFindSessionsCompleteDelegate::CreateUObject(this,&URailOnline::Found));
    if(!Sessions->FindSessions(0,Query.ToSharedRef()))Finish(Finding,false);
}
void URailOnline::OpenRoom()
{
    if(Busy()||Route==Direct||!Available())return;
    if(Route==Epic){
        const auto Id=Identity->GetUniquePlayerId(0);
        if(Id.IsValid()){
            const auto Account=Identity->GetUserAccount(*Id);
            if(Account)Account->SetUserAttribute(TEXT("display_name"),Nick);
        }
    }
    FOnlineSessionSettings Settings;
    Settings.bIsLANMatch=Route==Local;
    Settings.bUseLobbiesIfAvailable=Settings.bUsesPresence=Route==Epic;
    Settings.bShouldAdvertise=Settings.bAllowJoinInProgress=true;
    Settings.NumPublicConnections=4;
    Settings.Set(FName(TEXT("RAILGUID")),PublicId,EOnlineDataAdvertisementType::ViaOnlineService);
    Settings.Set(RailNick,Nick,EOnlineDataAdvertisementType::ViaOnlineService);
    Settings.Set(RailBuild,RailProtocol,EOnlineDataAdvertisementType::ViaOnlineService);
    Pending=Creating;Cancelled=false;Status=TEXT("Открываем рейс…");
    CreateHandle=Sessions->AddOnCreateSessionCompleteDelegate_Handle(FOnCreateSessionCompleteDelegate::CreateUObject(this,&URailOnline::Created));
    if(!Sessions->CreateSession(0,NAME_GameSession,Settings))Finish(Creating,false);
}
void URailOnline::JoinRoom()
{
    if(Busy()||Route==Direct||!Available()||!Results.IsValidIndex(Selected))return;
    Pending=Joining;Cancelled=false;Status=TEXT("Входим в комнату…");
    JoinHandle=Sessions->AddOnJoinSessionCompleteDelegate_Handle(FOnJoinSessionCompleteDelegate::CreateUObject(this,&URailOnline::Joined));
    if(!Sessions->JoinSession(0,NAME_GameSession,Results[Selected]))Finish(Joining,false);
}

void URailOnline::DeviceDone(bool Ok,bool Host)
{
    UE_LOG(LogTemp,Display,TEXT("RAIL_EPIC_LOGIN success=%d"),int(Ok));
    if(!Finish(SigningIn,Ok))return;
    if(!Host)Search();
    else Status=TEXT("Можно открыть рейс или задать свой код");
}

void URailOnline::Found(bool Ok)
{
    // UE 4.27 reports both a successful empty lobby search and a failed
    // request as false. Don't claim a connection error for an empty list.
    if(!Ok&&Route==Epic&&Pending==Finding&&!Cancelled){
        Finish(Finding,false);
        Status=TEXT("Epic · Рейсы не найдены. Повтори поиск");
        UE_LOG(LogTemp,Display,TEXT("RAIL_SEARCH results=0 epic_empty_or_failed=1"));
        return;
    }
    if(!Finish(Finding,Ok))return;
    for(const auto& Hit:Query->SearchResults){
        FString Build,Label;
        const auto& Settings=Hit.Session.SessionSettings;
        if(Hit.IsValid()&&Settings.Get(RailBuild,Build)&&Build==RailProtocol&&
            Settings.Get(RailNick,Label)&&ValidNick(Label)&&
            Settings.bIsLANMatch==(Route==Local)&&Hit.Session.NumOpenPublicConnections>0)
            Results.Add(Hit);
    }
    if(!FriendTarget.IsEmpty()){
        int Match=INDEX_NONE;
        for(int I=0;I<Results.Num();I++)if(RoomId(I)==FriendTarget)Match=I;
        FriendTarget.Reset();
        if(Match!=INDEX_NONE){Selected=Match;Status=TEXT("Друг найден. Введите код рейса");}
        else Status=TEXT("У друга нет открытого рейса");
        return;
    }
    if(!JoinTarget.IsEmpty()){
        int FoundIndex=INDEX_NONE;
        for(int I=0;I<Results.Num();I++)if(RoomId(I)==JoinTarget)FoundIndex=I;
        JoinTarget.Reset();
        if(FoundIndex!=INDEX_NONE){Selected=FoundIndex;JoinRoom();return;}
        Status=TEXT("Рейс недоступен. Повторите поиск позже");return;
    }
    if(!Results.Num())Status=TEXT("Рейсов пока нет. Обнови список");
    UE_LOG(LogTemp,Display,TEXT("RAIL_SEARCH results=%d"),Results.Num());
}

void URailOnline::Created(FName Name,bool Ok)
{
    if(Name==NAME_GameSession&&Finish(Creating,Ok))ReadyToHost=true;
}

void URailOnline::Joined(FName Name,EOnJoinSessionCompleteResult::Type Result)
{
    if(Name!=NAME_GameSession||!Finish(Joining,Result==EOnJoinSessionCompleteResult::Success))return;
    FString Target;
    if(Sessions->GetResolvedConnectString(Name,Target)){
        if(Route==Epic&&Target.StartsWith(TEXT("EOS:"))&&!Target.Contains(TEXT("?"))){
            Address=Target;return;
        }
        FString Host,Port;
        FIPv4Address IP;
        if(Route==Local&&Target.Split(TEXT(":"),&Host,&Port)&&FIPv4Address::Parse(Host,IP)){
            Address=IP.ToString()+TEXT(":38572");return;
        }
    }
    Leave();Status=TEXT("Нет адреса для подключения");
}
