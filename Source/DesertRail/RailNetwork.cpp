#include "RailMode.h"
#include "RailOnline.h"
#include "Engine/NetDriver.h"
#include "Engine/GameInstance.h"
#include "RailSession.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "Net/UnrealNetwork.h"
#include "Kismet/GameplayStatics.h"
#include "Interfaces/IPv4/IPv4Address.h"
#include "Serialization/BufferArchive.h"
#include "Serialization/MemoryReader.h"

void ARailMode::PreLogin(const FString& Options,const FString& Address,const FUniqueNetIdRepl& Id,FString& Reason)
{
    Super::PreLogin(Options,Address,Id,Reason);
    if(UGameplayStatics::ParseOption(Options,TEXT("RailVer"))!=TEXT("2"))Reason=TEXT("Version mismatch");
    else if(!URailOnline::ValidCode(JoinCode)||UGameplayStatics::ParseOption(Options,TEXT("RailPin"))!=JoinCode)Reason=TEXT("Invalid session code");
    else if(GetNumPlayers()>=4)Reason=TEXT("Server full");
}
void ARailWorld::GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& OutLifetimeProps)const
{
    Super::GetLifetimeReplicatedProps(OutLifetimeProps);
    DOREPLIFETIME(ARailWorld,Snapshot);
}
void ARailEngine::GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& OutLifetimeProps)const
{
    Super::GetLifetimeReplicatedProps(OutLifetimeProps);
    DOREPLIFETIME(ARailEngine,CrewNick);
    DOREPLIFETIME(ARailEngine,CrewId);
    DOREPLIFETIME(ARailEngine,Profession);
    DOREPLIFETIME(ARailEngine,Seat);
    DOREPLIFETIME(ARailEngine,Unconscious);
    DOREPLIFETIME(ARailEngine,Walking);
    DOREPLIFETIME(ARailEngine,CrewPos);
    DOREPLIFETIME(ARailEngine,CrewYaw);
    DOREPLIFETIME(ARailEngine,InCab);
}
void ARailEngine::ReportPose_Implementation(FVector P,float Yaw,bool Cab)
{
    if(!P.ContainsNaN()&&FMath::IsFinite(Yaw)&&P.GetAbsMax()<1.e7f){
        Walking=!Cab&&!Unconscious&&FVector::Dist2D(CrewPos,P)>.035f;
        CrewPos=P;CrewYaw=Yaw;InCab=Cab;
    }
}
void ARailEngine::RequestAction_Implementation(int Kind,int Id)
{
    auto* Host=Cast<ARailEngine>(UGameplayStatics::GetPlayerPawn(this,0));
    if(!Host||!Host->Core||Unconscious)return;
    auto& S=*Host->Core;
    if(Kind==2){
        if(!S.Run.Cars.IsValidIndex(Id)||S.Run.Cars[Id].Kind!=8||InCab)return;
        FVector P=S.LocalTrain(CrewPos,S.Centre(Id));
        if(FMath::Abs(P.Y)>2||FMath::Abs(P.X)>4.8f||FMath::Abs(P.Z-S.Deck)>.4f)return;
        for(TActorIterator<ARailEngine> It(GetWorld());It;++It)if(It->Unconscious){
            It->Unconscious=false;
            It->FirstAid(Profession==1?100:60,Id);
            Relay(0,0,TEXT("Товарищ вернулся в строй"),FVector::ZeroVector);return;
        }
    }
    if(Kind==0){
        for(auto& Site:S.Sites)if(Site.Id==Id&&!S.Run.Loot.Contains(Id)&&FVector::Dist(CrewPos,Site.LootPoint())<4){
            S.Run.Loot.Add(Id);ReceiveItem(0,Id);return;
        }
    }
    if(Kind==1&&S.Enemies.IsValidIndex(Id)&&FVector::Dist(CrewPos,S.Enemies[Id].At)<66)S.Enemies.RemoveAtSwap(Id);
}
void ARailEngine::ReceiveItem_Implementation(int Kind,int Id)
{
    if(Core&&Kind==0)Core->Supplies(Id);
}
URailOnline* FRailSession::Online()const
{
    return Owner->GetGameInstance()->GetSubsystem<URailOnline>();
}
void FRailSession::Disconnect()
{
    Online()->Leave();
    if(Linked||Guest)UGameplayStatics::OpenLevel(Owner,TEXT("/Engine/Maps/Entry"),true);
}
void FRailSession::Travel(const FString& Address)
{
    Online()->ActiveCode=Code;
    Online()->LastCode=Code;Online()->LastIP=HostIP;Online()->LastRoute=Online()->Route;
    Online()->LastRoom=Online()->RoomId(Online()->Selected);
    Online()->Travelling=true;
    CastChecked<APlayerController>(Owner->GetController())->ClientTravel(Address+TEXT("?RailVer=2?RailPin=")+Code,TRAVEL_Absolute);
    Say(TEXT("Подключение…"),6);
}
void FRailSession::Connect()
{
    auto* Net=Online();
    if(Net->Busy()&&!Net->ReadyToHost)return;
    if(!Net->Available()){Net->Choose(Net->Route,Page==16);return;}
    if(Page==17&&Net->Route!=URailOnline::Direct&&!Net->Results.Num()){Net->Search();return;}
    if(Page==16&&Code.IsEmpty())Code=FString::FromInt(FMath::RandRange(100000,999999));
    if(!URailOnline::ValidCode(Code)){Net->Status=TEXT("Введи все 6 цифр кода");return;}
    if(Page==16){
        if(Net->Route!=URailOnline::Direct&&!Net->ReadyToHost){Net->OpenRoom();return;}
        Net->ReadyToHost=false;
        auto* World=Owner->GetWorld();
        auto* Mode=World->GetAuthGameMode<ARailMode>();
        if(!Mode){Net->Leave();return;}
        Mode->JoinCode=Code;
        FURL URL;
        URL.Port=38572;
        const bool Epic=Net->Route==URailOnline::Epic;
        if(!Epic)URL.AddOption(TEXT("bUseIPSockets"));
        if(!World->Listen(URL)){
            Mode->JoinCode.Reset();Net->Leave();Say(TEXT("Не удалось открыть сервер"));return;
        }
        if(Epic&&World->GetNetDriver()->GetClass()->GetFName()!=FName(TEXT("NetDriverEOS"))){
            Mode->JoinCode.Reset();Linked=true;Net->Failure=TEXT("Сетевой драйвер Epic недоступен");Disconnect();return;
        }
        Net->ActiveCode=Mode->JoinCode;
        Linked=true;Menu(2);
        Say(FString(TEXT("Рейс открыт. Выйти — "))+Cap(RailKey::Leave));
        UE_LOG(LogTemp,Display,TEXT("RAIL_HOST route=%d"),int(Net->Route));
    }else if(Net->Route==URailOnline::Direct){
        FIPv4Address Addr;
        if(!FIPv4Address::Parse(HostIP,Addr)){Say(TEXT("Укажи IPv4 ведущего"));return;}
        Travel(Addr.ToString()+TEXT(":38572"));
    }else Net->JoinRoom();
}
void FRailSession::NetClick(float X,float Y)
{
    auto* Net=Online();
    if(X<0||X>=780)return;
    if(Net->EditingNick){
        if(Y>=250&&Y<478){
            int N=int(X/86)+int((Y-250)/57)*9;
            if(X<774&&N<36)NetKey(URailOnline::Letters()[N]);
        }else if(Y>=499&&Y<559)NetKey(X<260?27:X<520?8:13);
        return;
    }
    if(Y>=116&&Y<182&&X>=470&&!Net->Busy()){NetKey(78);return;}
    if(Y>=192&&Y<244&&!Net->Busy()){
        Net->Choose(URailOnline::ERoute(int(X/260)),Page==16);Row=0;return;
    }
    if(Y>=522&&Y<580){Connect();return;}
    if(Y<265||Y>=489)return;
    if(X>=528){
        const int N=int((X-528)/84)+3*int((Y-265)/56);
        NetKey(N<9?49+N:N==9?190:N==10?48:8);return;
    }
    if(Y>=370){Row=1;return;}
    if(Page!=17)return;
    if(Net->Route==URailOnline::Direct)Row=0;
    else if(X<60)NetKey(38);
    else if(X>=448)NetKey(40);
    else NetKey(82);
}
void FRailSession::NetKey(int K)
{
    auto* Net=Online();
    if(Net->EditingNick){
        if(K==27)Net->EditingNick=false;
        if(K==8&&!Net->NickDraft.IsEmpty())Net->NickDraft.LeftChopInline(1);
        if(((K>=65&&K<=90)||(K>=48&&K<=57))&&Net->NickDraft.Len()<12)Net->NickDraft.AppendChar(TCHAR(K));
        if(K==13&&!Net->NickDraft.IsEmpty()){
            Net->Nick=Net->NickDraft;Net->EditingNick=false;
            GConfig->SetString(TEXT("RailProfile"),TEXT("Nick"),*Net->Nick,GGameUserSettingsIni);
            GConfig->Flush(false,GGameUserSettingsIni);
        }
        return;
    }
    if(K==78&&!Net->Busy()){Net->EditingNick=true;Net->NickDraft.Reset();return;}
    if(K==27){
        if(Net->Travelling){Disconnect();UGameplayStatics::OpenLevel(Owner,TEXT("/Engine/Maps/Entry"),true);return;}
        Net->Leave();Menu(Page==16?2:0);return;
    }
    if(Net->Busy())return;
    if(K==37||K==39){Net->Choose(URailOnline::ERoute((Net->Route+(K==37?2:1))%3),Page==16);Row=0;return;}
    const bool Direct=Page==17&&Net->Route==URailOnline::Direct;
    if(Page==17&&!Direct){
        if(K==82){Net->Choose(Net->Route,false);return;}
        int N=Net->Results.Num();
        if(N&&(K==38||K==40))Net->Selected=(Net->Selected+(K==38?N-1:1))%N;
    }
    if(K==13){if(Direct&&Row==0)Row=1;else Connect();return;}
    if(K==9&&Direct){Row=1-Row;return;}
    bool Address=Direct&&Row==0;
    FString& Field=Address?HostIP:Code;
    if(K==8&&!Field.IsEmpty()){Field.LeftChopInline(1);Net->Status.Reset();}
    if(K>=96&&K<106)K-=48;
    if((K>=48&&K<=57)||(Address&&(K==190||K==110))){
        if(Field.Len()<(Address?15:URailOnline::CodeLength)){
            Field.AppendChar(K>=110?'.':TCHAR(K));Net->Status.Reset();
        }
    }
}
void FRailSession::Network(float Dt,const FRailInput& I)
{
    auto* World=Owner->GetWorld();
    Guest=World->GetNetMode()==NM_Client;
    auto* Net=Online();
    if(Guest)Net->Travelling=false;
    if(!Net->Failure.IsEmpty()){Say(Net->Failure,6);Net->Failure.Reset();}
    if(Page==16&&Net->ReadyToHost)Connect();
    if(Page==17&&!Net->Address.IsEmpty()){
        Travel(Net->Address);Net->Address.Reset();
    }
    if(!Linked&&!Guest)return;
    if(!HasProfile){
        HasProfile=true;
        Owner->Identify(Net->Nick,Net->PublicId,Net->Job);
    }
    auto* State=World->GetGameState<ARailWorld>();
    if(!State)return;
    bool Talk=!CrewMenu&&!Down&&I.Focus&&I.Held[Keys[RailKey::Voice]]&&Page==2&&!Panel&&!Sandbox;
    if(Talk!=Speaking){
        Speaking=Talk;
        CastChecked<APlayerController>(Owner->GetController())->ToggleSpeaking(Talk);
    }
    NetDelay-=Dt;
    if(NetDelay>0)return;
    NetDelay=.065f;
    Owner->ReportPose(Player,Yaw,Aboard);
    if(!Guest){
        FBufferArchive Data;
        Run.Serialize(Data);
        Data<<Speed;
        int N=Enemies.Num();Data<<N;
        for(auto& Walker:Enemies)Data<<Walker.At;
        if(Data.Num()<60000)State->Snapshot=Data;
        return;
    }
    if(State->Snapshot.Num()<90)return;
    FMemoryReader Data(State->Snapshot);
    FRailRun Copy;Copy.Serialize(Data);
    int N=0;float V=0;Data<<V<<N;
    if(Data.IsError()||N<0||N>100||Data.TotalSize()-Data.Tell()!=12*N)return;
    const FString Room=FString::FromInt(Net->LastRoute)+TEXT("/")+Net->LastRoom+TEXT("/")+Net->LastIP+TEXT("/")+Net->LastCode;
    if(Linked){
        FMemory::Memcpy(Copy.Stock,Run.Stock,sizeof(Run.Stock));
        Copy.Health=Run.Health;Copy.Food=Run.Food;Copy.Water=Run.Water;Copy.Charge=Run.Charge;
    }else{
        Menu(2);Linked=true;Aboard=true;
        Copy.Health=Copy.Food=Copy.Water=100;
        if(Net->CachedRoom==Room&&Net->CachedSeed==Copy.Seed){
            FMemory::Memcpy(Copy.Stock,Net->Pack,sizeof(Copy.Stock));
            Copy.Health=Net->Vitals[0];Copy.Food=Net->Vitals[1];Copy.Water=Net->Vitals[2];Copy.Charge=Net->Vitals[3];
            if(Sandbox)UE_LOG(LogTemp,Display,TEXT("CREW_TEST returned inventory=%d"),Copy.Stock[2]);
        }
        UE_LOG(LogTemp,Display,TEXT("NATIVE_CREW joined"));
    }
    Enemies.Reset();
    for(int IActor=0;IActor<N;IActor++){FVector P;Data<<P;Enemies.Add({P,0});}
    if(!Aboard&&TrainFloor(Player)>.01f&&FMath::Abs(Player.Y-Rail(Player.X))<4.5f&&Player.X<Run.Train&&Player.X>Centre(Run.Cars.Num())){
        float Side=Player.Y-Rail(Player.X);
        Player.X+=Copy.Train-Run.Train;Player.Y=Rail(Player.X)+Side;
    }
    // Replication refreshes the arrays every snapshot. Preserve local decals on matching cars.
    for(int CarIndex=0;CarIndex<Copy.Cars.Num()&&CarIndex<Run.Cars.Num();++CarIndex)
        if(Copy.Cars[CarIndex].Kind==Run.Cars[CarIndex].Kind)Copy.Cars[CarIndex].VisualId=Run.Cars[CarIndex].VisualId;
    for(auto& Parked:Copy.Park)for(const auto& Old:Run.Park)
        if(Old.Parked==Parked.Parked&&Old.Kind==Parked.Kind)Parked.VisualId=Old.VisualId;
    if(Linked&&Run.Seed==Copy.Seed)for(int Id:Copy.Ruins)if(!Run.Ruins.Contains(Id)){
        Fell.Add(Id,Time);Marks.RemoveAll([Id](const FMark& M){return M.Id==-2-Id;});
    }
    Net->CachedRoom=Room;Net->CachedSeed=Copy.Seed;
    FMemory::Memcpy(Net->Pack,Copy.Stock,sizeof(Net->Pack));
    Net->Vitals[0]=Copy.Health;Net->Vitals[1]=Copy.Food;Net->Vitals[2]=Copy.Water;Net->Vitals[3]=Copy.Charge;
    Run=MoveTemp(Copy);Speed=V;
    if(Aboard)Player={Run.Train,Rail(Run.Train),Deck};
}
void FRailSession::Peers()
{
    if(!Linked)return;
    for(TActorIterator<ARailEngine> It(Owner->GetWorld());It;++It){
        if(*It==Owner||It->Seat<0)continue;
        FVector P=It->InCab?OnTrain(Run.Train,-3.52f-(It->Seat/2)*1.24f,It->Seat%2?-.96f:.42f,Deck):It->CrewPos;
        if(FVector::DistSquared(P,It->SmoothPos)>9||It->InCab)It->SmoothPos=P;
        else It->SmoothPos=FMath::VInterpTo(It->SmoothPos,P,Owner->GetWorld()->DeltaTimeSeconds,17);
        if(FVector::DistSquared(P,Eye)>40000||FVector::DistSquared(Eye,It->SmoothPos+FVector(0,0,1.56f))<.19f)continue;
        Figure(*It,It->SmoothPos);
    }
}
