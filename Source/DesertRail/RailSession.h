#pragma once
#include "RailBridge.h"
#include "RailKeys.h"

struct FRailCar
{
    int32 Kind=0,Paint=0;
    int32 VisualId=0; // Session-only identity, follows shunting and uncoupling.
    float Crop=-1;
    bool Closed=false;
    bool HasDoors()const{return Kind==4||Kind==5||Kind==8;}
    bool Covered()const{return Kind==2||Kind>=4;}
    int32 Prop=-1;
    FVector Place=FVector(1,1,.4);
    FRotator Rotation=FRotator::ZeroRotator;
    float Parked=-1;
    friend FArchive& operator<<(FArchive& Ar,FRailCar& C)
    {
        return Ar<<C.Kind<<C.Paint<<C.Crop<<C.Closed<<C.Prop<<C.Place<<C.Rotation<<C.Parked;
    }
};
struct FRailRun
{
    int32 Seed=12,Day=1,Stage=0,Paint=0,Upgrade=0;
    float Train=0,Fuel=50,Health=100,Food=100,Water=100,Condition=100,Clock=0,Weather=0,Battery=86,Charge=100;
    int32 Stock[7]={3,3,1,2,0,15,2};
    bool Lights=true,School=false,Reverse=false;
    TArray<FRailCar> Cars,Park;
    TSet<int32> Loot,Left,Fixed;
    int32 Storage[3]={};
    int32 Motor=0,Danger=1,SkyMode=0,DayRate=1;
    float Mud=0;
    TSet<int32> Ruins;
    void Serialize(FArchive& Ar,bool Extended=true);
};
struct FRailWalker {FVector At;float Cool=0;};
struct FRailSite
{
    int32 Id,Kind;
    FVector At;
    int Architecture()const
    {
        int Variant=FMath::Abs(Id)%3;
        return Kind==0 && Variant ? 19+Variant : Kind;
    }
    FVector LootPoint()const
    {
        return At+(Kind==12?FVector(0,40,-4):FVector(0,Kind>=10?24:0,0));
    }
    bool Contains(FVector Point,bool Shelter)const;
};
struct FRailVertex {FVector Pos;int8 NX,NY,NZ,Tag;uint8 R,G,B,A;};
static_assert(sizeof(FRailVertex)==20,"Bad mesh layout");
struct FRailLayer
{
    TArray<FVector> P;
    TArray<uint64> B;
    TArray<FColor> C;
    TArray<FVector2D> T;
    void Clear(){P.Reset();B.Reset();C.Reset();T.Reset();}
    void Vertex(FVector V,FVector N,FColor Color,int32 Tag);
};
class FRailSession
{
public:
    FRailSession(class ARailEngine* InOwner,bool Test);
    ~FRailSession();
    bool Tick(const FRailInput& I,FRailFrame& Frame);
    void Preview(int Frame);
    void Draw(class ARailHUD& Hud,float Width,float Height);
private:
    friend class ARailEngine;
    ARailEngine* Owner;
    FString HostIP,Code;
    class URailOnline* Online() const;
    void NetClick(float X,float Y);
    void Travel(const FString& Address);
    float NetDelay=0,NetAge=0;
    bool Guest=false,Linked=false,Speaking=false;
    void Network(float Dt,const FRailInput& I);
    void Peers();
    void Connect();
    void Disconnect();
    void Supplies(int32 Id);
    void NetKey(int K);
    int CrewMenu=0;
    bool HasProfile=false,Down=false,Russian=true;
    FString Draft,SocialNote;
    struct FLine { FString Text; float Until; };
    TArray<FLine> Log;
    struct FPin { FString Name; FVector At; float Until; int Car; };
    TMap<FString,FPin> Pins;
    TMap<int32,int32> Damage;
    TMap<int32,float> Fell;
    void Collapse(const FRailSite& S);
    void HitHouse(int Id,FVector HitAt);
    void Figure(ARailEngine* Peer,FVector At);
    void CrewInputAction(int Button);
    bool CrewInput(const FRailInput& I);
    struct FCrewButton {FBox2D Rect; FString Caption; int Id;};
    TArray<FCrewButton> CrewButtons(float W,float H)const;
    void Ping();
    void ChatLine(const FString& Value);
    bool Sandbox;
    FRailRun Run;
    TMap<FString,TArray<FRailVertex>> Models;
    FRailLayer Layers[4];
    TArray<FRailWalker> Enemies;
    TArray<FRailSite> Sites;
    FVector Player=FVector::ZeroVector,Eye=FVector::ZeroVector;
    FRotator Camera=FRotator::ZeroRotator;
    int32 Page=0,Panel=0,Row=0,Slot=0,From=0,Item=0,Editing=-1,Drag=-1,Channel=0,Remap=-1;
    int32 Keys[RailKey::Count]={};
    int KeyTab=0,Conflict=-1;
    void DefaultKeys();
    void Bind(int Action,int Key);
    void ReadOptions(const TArray<uint8>& Data);
    void TestKeys();
    FString Cap(int Action)const{return KeyCap(Keys[Action]);}
    int32 Options[10]={220,1,1,1,1,1,85,10,75,1};
    int32 Order[7]={0,1,2,3,4,5,6};
    float Time=0,Speed=0,Yaw=0,Pitch=-12,Jump=0,Spawn=0,Hit=0,Flash=0,MessageTime=0,Cut=0,Intro=0,Angle=0,Roll=0,Note=0,VoiceDelay=0;
    bool Aboard=true,Cab=false,Lamp=false,Riding=false,Quit=false,Radio=false;
    FString Message,Hint,SlotText[5];
    TWeakObjectPtr<class UAudioComponent> Voice,Effect;
    void Say(FString Text,float Seconds=3);
    void Audio(const FString& Id,bool Talk=true);
    void SaveOptions(bool Write);
    bool Save(int32 Index);
    bool SlotExists(int Index)const;
    void TouchInput(FRailInput& I);
    bool TouchUI=false;
    struct FButton {
        float X,Y;int Action;const TCHAR* Caption;float Radius=0;
        bool Hit(FVector2D P)const{
            P-=FVector2D(X,Y);
            return Radius>0?P.SizeSquared()<=FMath::Square(Radius+5):FMath::Abs(P.X)<=54&&FMath::Abs(P.Y)<=34;
        }
    };
    FVector2D StickBase=FVector2D::ZeroVector,StickCap=FVector2D::ZeroVector;
    int StickFinger=-1;
    uint64 TouchPressed=0;
    void TouchFrame(FRailInput& I,int32& Count,const FVector2D* Points);
    TArray<FButton> TouchButtons(float W,float H)const;
    FVector2D Fingers[10]={};
    int TouchRole[10]={};
    bool Load(int32 Index,FRailRun& Out);
    void Refresh();
    void DeleteSlot(int Index);
    void Start(bool Resume);
    void Menu(int32 Next);
    int Cost(int N,int Resource)const;
    void Choose(int32 Step);
    void Input(const FRailInput& I);
    void Simulate(const FRailInput& I,float Dt);
    void Interact(bool Do);
    void Encounter(float Dt);
    FRailLayer GroundBuffer;
    int GroundRadius=0,GroundOrigin=0,GroundSeed=0;
    FIntPoint GroundCentre=FIntPoint::ZeroValue;
    void Clearance(float D,float& West,float& East)const;
    float Ground(float X,float Y)const;
    void UploadGround(class URailMesh* Mesh,bool Hidden);
    void TestGround()const;
    void Landscape();
    void Scene(FRailFrame& F);
    void World(FRailFrame& F);
    void Model(const FString& Id,FVector At,FRotator R=FRotator::ZeroRotator,FVector Scale=FVector::OneVector,int32 Paint=0);
    void Box(FVector Base,FVector Size,FColor C,int Tag=0);
    void Face(FVector A,FVector B,FVector C,FVector D,FColor Color,int Tag=0);
    void TrainModel(float Z,FRailCar* Car);
    struct FCloud {FVector At,Velocity;float Age,Life,Size,Seed;};
    struct FSurfaceRange {int First,End,Id;FVector At;FQuat Rot;};
    struct FTrace {FVector At,Normal;float Distance;int Body;};
    struct FMark {FVector At,Normal;int Id,Seed;float Born;bool Blood;};
    TArray<FCloud> Clouds;
    TArray<FSurfaceRange> Bodies;
    TArray<FMark> Marks;
    TArray<FVector> BulbPositions;
    int SolidEnd=0,NextBody=1;
    float ExhaustDelay=0,LastSpeed=0,LastHeading=0;
    FVector2D Swing=FVector2D::ZeroVector,SwingRate=FVector2D::ZeroVector;
    void UpdateEffects(float Dt);
    void DrawEffects(FRailFrame& F);
    void Pendants(FVector At,FRotator R,bool Moving);
    FTrace TraceSurface(FVector Start,FVector Dir,float Range)const;
    void Stain(FTrace Impact,bool Blood);
    void DrawMark(const FMark& Mark);
    void Track(float Z,bool Other);
    float Rail(float D,bool Other=false) const;
    float Heading(float D) const;
    float Night() const;
    // Dimensions in Tools/train.js, metres relative to the track centre.
    static constexpr float Deck=1.53f,PitchCar=11.2f,FirstCar=12.65f,CabDoor=-4.18f;
    float ExitSide=1;
    float Centre(int32 I)const{return Run.Train-FirstCar-I*PitchCar;}
    FVector LocalTrain(FVector Point,float D)const;
    FVector OnTrain(float D,float X,float Side,float Z)const;
    float TrainFloor(FVector Point)const;
    void TestTrain();
    int32 CarAt()const;
    bool Has(int32 Kind)const;
    bool Clear(FVector At)const;
    bool Inside()const;
    bool TitleDelete=false,NewConfirm=false;
    bool ReadySlot()const{return SlotText[Slot]!=TEXT("Свободно");}
    FBox2D MenuButton(int N,float W,float H)const;
    int32 Rows()const;
    FString Label(int32 N)const;
    float GapToTrain()const{return FVector::Dist2D(Player,FVector(Run.Train,Rail(Run.Train),0));}
    static FString KeyCap(int K);
    void Fire();
    void TrainAudio();
    int32 Origin=0;
    int32 CursorX=0,CursorY=0;
    int32 Hover=-1,ReturnPage=0;
    float Base(float X)const{return X-Origin;}
    static constexpr float Village=404;
};
