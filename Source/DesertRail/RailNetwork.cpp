#include "RailMode.h"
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
    if(JoinCode.Len()!=6||UGameplayStatics::ParseOption(Options,TEXT("RailPin"))!=JoinCode)Reason=TEXT("Invalid session code");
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
    DOREPLIFETIME(ARailEngine,CrewPos);
    DOREPLIFETIME(ARailEngine,CrewYaw);
    DOREPLIFETIME(ARailEngine,InCab);
}
void ARailEngine::ReportPose_Implementation(FVector P,float Yaw,bool Cab)
{
    if(!P.ContainsNaN()&&FMath::IsFinite(Yaw)&&P.GetAbsMax()<1.e7f){
        CrewPos=P;CrewYaw=Yaw;InCab=Cab;
    }
}
void ARailEngine::RequestAction_Implementation(int Kind,int Id)
{
    auto* Host=Cast<ARailEngine>(UGameplayStatics::GetPlayerPawn(this,0));
    if(!Host||!Host->Core)return;
    auto& S=*Host->Core;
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
void FRailSession::Disconnect()
{
    if(Linked||Guest)UGameplayStatics::OpenLevel(Owner,TEXT("/Engine/Maps/Entry"),true);
}
void FRailSession::Connect()
{
    if(Code.Len()!=6){Say(TEXT("Введи шесть цифр"));return;}
    if(Page==16){
        auto* Mode=Owner->GetWorld()->GetAuthGameMode<ARailMode>();
        if(!Mode)return;
        Mode->JoinCode=Code;
        FURL URL;
        URL.Port=38572;
        if(!Owner->GetWorld()->Listen(URL)){Say(TEXT("Не удалось открыть сервер"));return;}
        Linked=true;Menu(2);Say(FString(TEXT("Сервер открыт. Закрыть сеанс — "))+Cap(RailKey::Leave));
    }else{
        FIPv4Address Addr;
        if(!FIPv4Address::Parse(HostIP,Addr)){Say(TEXT("Укажи IPv4 ведущего"));return;}
        auto* PC=CastChecked<APlayerController>(Owner->GetController());
        PC->ClientTravel(Addr.ToString()+TEXT(":38572?RailPin=")+Code,TRAVEL_Absolute);
        Say(TEXT("Подключение…"),6);
    }
}
void FRailSession::NetKey(int K)
{
    if(K==27){Menu(Page==16?2:0);return;}
    if(K==13){if(Page==17&&Row==0)Row=1;else Connect();return;}
    if(K==9&&Page==17){Row=1-Row;return;}
    FString& Field=Page==17&&Row==0?HostIP:Code;
    if(K==8&&!Field.IsEmpty())Field.LeftChopInline(1);
    if(K>=96&&K<106)K-=48;
    bool Address=Page==17&&Row==0;
    if((K>=48&&K<=57)||(Address&&K==190)){
        if(Field.Len()<(Address?15:6))Field.AppendChar(K==190?'.':TCHAR(K));
    }
}
void FRailSession::Network(float Dt,const FRailInput& I)
{
    auto* World=Owner->GetWorld();
    Guest=World->GetNetMode()==NM_Client;
    if(!Linked&&!Guest)return;
    auto* State=World->GetGameState<ARailWorld>();
    if(!State)return;
    bool Talk=I.Focus&&I.Held[Keys[RailKey::Voice]]&&Page==2&&!Panel&&!Sandbox;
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
    if(Linked){
        FMemory::Memcpy(Copy.Stock,Run.Stock,sizeof(Run.Stock));
        Copy.Health=Run.Health;Copy.Food=Run.Food;Copy.Water=Run.Water;Copy.Charge=Run.Charge;
    }else{
        Menu(2);Linked=true;Aboard=true;
        Copy.Health=Copy.Food=Copy.Water=100;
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
    Run=MoveTemp(Copy);Speed=V;
    if(Aboard)Player={Run.Train,Rail(Run.Train),Deck};
}
void FRailSession::Peers()
{
    if(!Linked)return;
    for(TActorIterator<ARailEngine> It(Owner->GetWorld());It;++It){
        if(*It==Owner||It->InCab)continue;
        FVector P=It->CrewPos;
        if(FVector::DistSquared(P,Eye)>40000)continue;
        Model(TEXT("traveler"),P,FRotator(0,It->CrewYaw,0));
    }
}
