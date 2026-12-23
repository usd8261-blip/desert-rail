#pragma once
#include "CoreMinimal.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "Interfaces/OnlineSessionInterface.h"
#include "Interfaces/OnlineIdentityInterface.h"
#include "OnlineSessionSettings.h"
#include "RailOnline.generated.h"

// A client changes pawns when it travels. Keep the online session until it leaves the world.
UCLASS()
class URailOnline : public UGameInstanceSubsystem
{
    GENERATED_BODY()
public:
    enum ERoute { Direct, Local, Epic };
    ERoute Route=Direct;
    FString Status,Address,Failure;
    // Kept across client travel, never advertised as a lobby attribute.
    FString ActiveCode,PublicId,LastCode,LastRoom,LastIP,JoinTarget,FriendTarget;
    ERoute LastRoute=Direct;
    TArray<FString> Friends;
    int32 Job=0;
    bool TestReturn=false;
    FString CachedRoom;
    int32 CachedSeed=0,Pack[7]={};
    float Vitals[4]={};
    FString RoomId(int Index)const;
    void ProfileSave();
    static constexpr int32 CodeLength=6;
    static bool ValidCode(const FString& Value){
        if(Value.Len()!=CodeLength)return false;
        for(TCHAR C:Value)if(C<'0'||C>'9')return false;
        return true;
    }
    FString Nick,NickDraft;
    bool EditingNick=false;
    static const TCHAR* Letters(){return TEXT("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789");}
    void DeviceDone(bool Success,bool Host);
    TArray<FOnlineSessionSearchResult> Results;
    int32 Selected=0;
    bool ReadyToHost=false,Travelling=false;
    virtual void Initialize(FSubsystemCollectionBase& Collection) override;
    virtual void Deinitialize() override;
    void Choose(ERoute NewRoute,bool Host);
    void Search();
    void OpenRoom();
    void JoinRoom();
    void Leave();
    bool Busy() const {return Pending!=Idle||Travelling||ReadyToHost||!Address.IsEmpty();}
    bool Available() const;
    FString HostAt(int Index) const;
private:
    enum EAction {Idle,SigningIn,Finding,Creating,Joining} Pending=Idle;
    bool Cancelled=false;
    IOnlineSessionPtr Sessions;
    IOnlineIdentityPtr Identity;
    TSharedPtr<FOnlineSessionSearch> Query;
    FDelegateHandle FindHandle,CreateHandle,JoinHandle;
    void ClearCallbacks();
    bool Finish(EAction Task,bool Success);
    void Found(bool Ok);
    void Created(FName Name,bool Ok);
    void Joined(FName Name,EOnJoinSessionCompleteResult::Type Result);
    void Failed(UWorld* World,UNetDriver* Driver,ENetworkFailure::Type Kind,const FString& Error);
    void TravelFailed(UWorld* World,ETravelFailure::Type Kind,const FString& Error);
};
