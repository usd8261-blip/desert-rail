#include "RailSession.h"
#include "RailMode.h"
#include "Serialization/BufferArchive.h"
#include "Serialization/MemoryReader.h"
#include "Components/AudioComponent.h"
#include "Sound/SoundWaveProcedural.h"
#include "Kismet/GameplayStatics.h"
#include "Misc/FileHelper.h"

namespace {
FString RootPath(){return FPaths::ProjectContentDir()/TEXT("RailData");}
FString PathFor(int I,bool Test){
#if PLATFORM_ANDROID
    FString Root=FPaths::ProjectSavedDir()/(Test?TEXT("NativeTest"):TEXT("Runs"));
#else
    FString Root=Test?FPaths::ProjectSavedDir()/TEXT("NativeTest"):FPlatformMisc::GetEnvironmentVariable(TEXT("LOCALAPPDATA"))/TEXT("DesertRailNative");
 #endif
    if(Test&&FParse::Param(FCommandLine::Get(),TEXT("RailNetGuest")))Root/=TEXT("NetGuest");
    return Root/FString::Printf(TEXT("run-%d.sav"),I+1);
}
bool WriteFile(const FString& Path,const TArray<uint8>& Data)
{
    IFileManager::Get().MakeDirectory(*FPaths::GetPath(Path),true);
    FString Temp=Path+TEXT(".tmp");
    return FFileHelper::SaveArrayToFile(Data,*Temp)&&IFileManager::Get().Move(*Path,*Temp,true);
}
bool Legacy(const TArray<uint8>& Data,FRailRun& Out)
{
    if(Data.Num()<140||Data.Num()>16777216||FMemory::Memcmp(Data.GetData(),"DESERT-RAIL\x08",12))return false;
    uint32 Check=0x811c9dc5,Stored=0;
    for(int I=0;I<Data.Num()-4;I++)Check=(Check^Data[I])*16777619u;
    FMemory::Memcpy(&Stored,Data.GetData()+Data.Num()-4,4);
    if(Stored!=Check)return false;
    FMemoryReader A(Data);
    A.Seek(12);
    int64 Seed=0,Origin=0;
    float Speed=0;
    A<<Seed<<Origin<<Out.Train<<Speed<<Out.Fuel;
    Out.Seed=int32(Seed)&65535;
    Out.Train+=Origin;
    A.Seek(A.Tell()+26);
    A<<Out.Day<<Out.Clock<<Out.Weather<<Out.Health<<Out.Food<<Out.Water;
    for(int I:{4,2,3,0,1,5})A<<Out.Stock[I];
    auto Byte=[&](){uint8 V=0;A<<V;return V;};
    auto Count=[&](){uint32 N=0;A<<N;if(N>65536){A.SetError();return 0u;}return N;};
    auto Skip=[&](int64 N){if(N<0||N>A.TotalSize()-A.Tell()){A.SetError();return;}A.Seek(A.Tell()+N);};
    auto Array=[&](int Size){Skip(Count()*Size);};
    uint32 Cars=Count();
    if(Cars>128)return false;
    for(uint32 I=0;I<Cars;I++){FRailCar C;C.Kind=Byte();if(C.Kind>=8)return false;Out.Cars.Add(C);}
    Skip(1);
    A<<Out.Condition<<Out.Storage[2]<<Out.Storage[0]<<Out.Storage[1];
    Skip(9);
    for(int Size:{5,9,9,8,8})Array(Size);
    if(Byte())Skip(8);
    Skip(8);Array(20);Array(8);Array(24);
    Skip(24);Array(8);Skip(4);Array(5);Array(29);Skip(12);
    Out.Stage=Byte();A<<Out.Battery;Out.Lights=Byte()!=0;
    Skip(1);Out.Paint=Byte();Skip(2);Array(8);Skip(4);Out.School=Byte()!=0;
    return !A.IsError()&&Out.Stage<=3&&Out.Day>0&&Out.Clock>=0&&Out.Clock<160&&Out.Health>=0&&Out.Health<=100&&Out.Train>=0&&Out.Train<1.e7f&&FMath::IsFinite(Out.Fuel);
}
}
void FRailRun::Serialize(FArchive& Ar,bool Extended)
{
    Ar<<Seed<<Day<<Stage<<Paint<<Upgrade<<Train<<Fuel<<Health<<Food<<Water<<Condition<<Clock<<Weather<<Battery<<Charge;
    for(int& N:Stock)Ar<<N;
    Ar<<Lights<<School<<Reverse<<Cars<<Park<<Loot<<Left<<Fixed;
    for(int& N:Storage)Ar<<N;
    if(Extended)Ar<<Motor<<Danger<<SkyMode<<DayRate<<Mud<<Ruins;
    if(Ar.IsLoading()&&(Motor<0||Motor>2||Danger<0||Danger>2||SkyMode<0||SkyMode>2||DayRate<0||DayRate>2||
        !FMath::IsFinite(Mud)||Mud<0||Mud>1||Cars.ContainsByPredicate([](const FRailCar& C){return C.Kind<0||C.Kind>8;})))Ar.SetError();
}
bool FRailSession::SlotExists(int Index)const{return FPaths::FileExists(PathFor(Index,Sandbox));}
bool FRailSession::Save(int32 Index)
{
    FBufferArchive A;
    uint32 Magic=0x44524e03;
    A<<Magic;Run.Serialize(A);
    uint32 CRC=FCrc::MemCrc32(A.GetData(),A.Num());A<<CRC;
    return WriteFile(PathFor(Index,Sandbox),A);
}
bool FRailSession::Load(int32 Index,FRailRun& Out)
{
    TArray<uint8> B;
    if(!FFileHelper::LoadFileToArray(B,*PathFor(Index,Sandbox))||B.Num()<90||B.Num()>16777216)return false;
    uint32 CRC;
    FMemory::Memcpy(&CRC,B.GetData()+B.Num()-4,4);
    if(CRC!=FCrc::MemCrc32(B.GetData(),B.Num()-4))return false;
    FMemoryReader A(B);
    uint32 Magic=0;A<<Magic;
    if(Magic!=0x44524e01&&Magic!=0x44524e02&&Magic!=0x44524e03)return false;
    Out.Serialize(A,Magic==0x44524e03);
    if(!A.IsError()&&Magic==0x44524e01){
        // Keep parked cars behind the longer consist without moving the locomotive.
        Out.Park.Sort([](const FRailCar& ACar,const FRailCar& BCar){return ACar.Parked>BCar.Parked;});
        float Limit=Out.Train-FirstCar-Out.Cars.Num()*PitchCar;
        for(auto& Car:Out.Park){
            Car.Parked=FMath::Min(Car.Parked,Limit);
            Limit=Car.Parked-PitchCar;
        }
    }
    return !A.IsError() && A.Tell()==B.Num()-4 && Out.Day>0 && Out.Train>=0;
}
void FRailSession::Refresh()
{
    for(int I=0;I<5;I++){
        FRailRun Data;
        SlotText[I]=Load(I,Data)?FString::Printf(TEXT("День %d   /   %.2f км   /   %d ваг."),Data.Day,Data.Train*.001f,Data.Cars.Num()):TEXT("Свободно");
    }
}
void FRailSession::DefaultKeys()
{
    for(int I=0;I<RailKey::Count;++I)Keys[I]=RailKey::Bindings[I].Code;
}
void FRailSession::Bind(int Action,int Key)
{
    for(int& Other:Keys)if(Other==Key){Other=Keys[Action];break;}
    Keys[Action]=Key;
}
void FRailSession::ReadOptions(const TArray<uint8>& Data)
{
    const bool LegacyKeys=Data.Num()==sizeof(Options)+12*sizeof(int32);
    if(!LegacyKeys&&Data.Num()!=sizeof(Options)+sizeof(Keys)&&Data.Num()!=sizeof(Options)+38*sizeof(int32))return;
    int32 Values[10+RailKey::Count]={};
    FMemory::Memcpy(Values,Data.GetData(),Data.Num());
    for(int I=0;I<10;I++)if(Values[I]<0||Values[I]>400)return;
    if(Values[0]<60||Values[6]<60||Values[6]>110)return;
    FMemory::Memcpy(Options,Values,sizeof(Options));
    DefaultKeys();
    const int Total=(Data.Num()-sizeof(Options))/sizeof(int32);
    for(int I=0;I<Total;I++)if(RailKey::Supported(Values[10+I]))Bind(I,Values[10+I]);
}
void FRailSession::SaveOptions(bool Write)
{
    if(Sandbox)return;
    FString Path=PathFor(0,false)+TEXT(".cfg");
    TArray<uint8> Data;
    if(Write){
        Data.Append((uint8*)Options,sizeof(Options));Data.Append((uint8*)Keys,sizeof(Keys));WriteFile(Path,Data);
    }else if(FFileHelper::LoadFileToArray(Data,*Path))ReadOptions(Data);
}
FRailSession::FRailSession(ARailEngine* InOwner,bool Test):Owner(InOwner),Sandbox(Test)
{
    TouchUI=PLATFORM_ANDROID||(Sandbox&&FParse::Param(FCommandLine::Get(),TEXT("RailTouchTest")));
    TArray<FString> Names;
    IFileManager::Get().FindFiles(Names,*(RootPath()/TEXT("*.mesh")),true,false);
    for(auto& Name:Names){
        TArray<uint8> B;
        if(!FFileHelper::LoadFileToArray(B,*(RootPath()/Name))||B.Num()%60)continue;
        auto& M=Models.Add(FPaths::GetBaseFilename(Name));
        M.SetNumUninitialized(B.Num()/20);FMemory::Memcpy(M.GetData(),B.GetData(),B.Num());
        // Shared palette used by the building generator and legacy rail segments.
        const bool Prop=Name.StartsWith(TEXT("prop"));
        const bool Track=Name==TEXT("rail.mesh")||Name==TEXT("far.mesh");
        if(Prop||Track||Name.StartsWith(TEXT("house"))||Name.StartsWith(TEXT("cottage"))||Name.StartsWith(TEXT("site"))){
            for(auto& Pt:M)if(!Pt.Tag){
                const int RGB=Pt.R*65536+Pt.G*256+Pt.B;
                if(Prop)Pt.Tag=Pt.R>Pt.B+13?11:10;
                else if(Track)Pt.Tag=RGB==0x9a6d4b||RGB==0x583b31||RGB==0x937351||RGB==0x6a4937?11:10;
                else if(RGB==0x714532||RGB==0xaa7144||RGB==0x98633f)Pt.Tag=11;
                else if(RGB==0x39464a||RGB==0x687579||RGB==0x384849)Pt.Tag=10;
            }
        }
    }
    UE_LOG(LogTemp,Display,TEXT("NATIVE_MODELS %d"),Models.Num());
    DefaultKeys();
#if PLATFORM_ANDROID
    Options[0]=100;Options[1]=Options[3]=Options[4]=Options[9]=0;
#endif
    SaveOptions(false);
    if(!Sandbox){
#if PLATFORM_WINDOWS
        FString Home=FPlatformMisc::GetEnvironmentVariable(TEXT("LOCALAPPDATA"));
        for(int I=0;I<5;I++){
            FString Path=PathFor(I,false);
            if(FPaths::FileExists(Path)||FPaths::FileExists(Path+TEXT(".deleted")))continue;
            for(auto Dir:{TEXT("DesertRailUE"),TEXT("DesertRail")}){
                FString Old=Home/Dir/(I?FString::Printf(TEXT("journey.%d.sav"),I+1):FString(TEXT("journey.sav")));
                TArray<uint8> Buffer;FRailRun Copy;
                if(FFileHelper::LoadFileToArray(Buffer,*Old)&&Legacy(Buffer,Copy)){Run=Copy;Save(I);break;}
            }
        }
        Run=FRailRun();
#endif
    }else{
        FRailRun Probe;TArray<uint8> Data;
        if(FFileHelper::LoadFileToArray(Data,*(FPaths::ProjectSavedDir()/TEXT("NativeTest/legacy.sav")))){
            bool OK=Legacy(Data,Probe);
            UE_LOG(LogTemp,Display,TEXT("NATIVE_IMPORT %d day=%d cars=%d stage=%d"),OK,Probe.Day,Probe.Cars.Num(),Probe.Stage);
        }
        for(int I=0;I<5;I++){
            Run.Day=I+7;Run.Cars.AddDefaulted();
            FRailRun Copy;
            if(!Save(I)||!Load(I,Copy)||Copy.Day!=Run.Day||Copy.Cars.Num()!=I+1)UE_LOG(LogTemp,Error,TEXT("Native slot check failed"));
        }
        Run=FRailRun();
    }
    Refresh();
}
FRailSession::~FRailSession()
{
    if(Voice.IsValid())Voice->Stop();
    if(Effect.IsValid())Effect->Stop();
}
void FRailSession::DeleteSlot(int Index)
{
    auto Path=PathFor(Index,Sandbox);
    if(WriteFile(Path+TEXT(".deleted"),TArray<uint8>{1})&&IFileManager::Get().Delete(*Path,false))Refresh();
    else Say(TEXT("Не удалось удалить рейс"));
}
void FRailSession::Audio(const FString& Id,bool Talk)
{
    if(!Options[8])return;
    TArray<uint8> Samples;
    if(!FFileHelper::LoadFileToArray(Samples,*(RootPath()/(Id+TEXT(".pcm")))))return;
    auto& Handle=Talk?Voice:Effect;
    if(Handle.IsValid())Handle->Stop();
    auto* Wave=NewObject<USoundWaveProcedural>(Owner);
    Wave->SetSampleRate(22050);Wave->NumChannels=1;
    Wave->Duration=Samples.Num()/44100.f;Wave->bLooping=false;
    Wave->QueueAudio(Samples.GetData(),Samples.Num());
    Handle=UGameplayStatics::SpawnSound2D(Owner,Wave,Options[8]*.01f);
    if(Handle.IsValid())Handle->FadeOut(Wave->Duration+.03f,.95f);
}
