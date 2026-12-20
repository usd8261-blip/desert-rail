#include "RailOnline.h"
#if defined(RAIL_DEVICE)
// Match the access specifier used to build the UE 4.27 monolithic module (MSVC ABI).
#define ONLINESUBSYSTEMEOS_PACKAGE 1
#include "OnlineSubsystemEOS.h"
#include "UserManagerEOS.h"
#include "eos_connect.h"

namespace {
struct FRailDeviceRequest {
    TWeakObjectPtr<URailOnline> Owner;
    bool Host;
    EOS_HConnect Handle;
    static void EOS_CALL Logged(const EOS_Connect_LoginCallbackInfo* Data){
        TUniquePtr<FRailDeviceRequest> Request(static_cast<FRailDeviceRequest*>(Data->ClientData));
        auto* Online=Request->Owner.Get();
        if(!Online)return;
        auto* Service=static_cast<FOnlineSubsystemEOS*>(IOnlineSubsystem::Get(TEXT("EOS")));
        const bool Ok=Data->ResultCode==EOS_EResult::EOS_Success&&Data->LocalUserId&&Service&&Service->UserManager&&Service->ConnectHandle==Request->Handle;
        UE_LOG(LogTemp,Display,TEXT("RAIL_DEVICE_LOGIN result=%d"),int(Data->ResultCode));
        // Register the Connect-only identity with UE4's lobby and socket interfaces.
        if(Ok)Service->UserManager->FullLoginCallback(0,nullptr,Data->LocalUserId);
        Online->DeviceDone(Ok&&Online->Available(),Request->Host);
    }
    static void EOS_CALL Created(const EOS_Connect_CreateDeviceIdCallbackInfo* Data){
        TUniquePtr<FRailDeviceRequest> Request(static_cast<FRailDeviceRequest*>(Data->ClientData));
        auto* Online=Request->Owner.Get();
        if(!Online)return;
        UE_LOG(LogTemp,Display,TEXT("RAIL_DEVICE_CREATE result=%d"),int(Data->ResultCode));
        if(Data->ResultCode!=EOS_EResult::EOS_Success&&Data->ResultCode!=EOS_EResult::EOS_DuplicateNotAllowed){
            Online->DeviceDone(false,Request->Host);return;
        }
        FTCHARToUTF8 Name(*Online->Nick);
        EOS_Connect_Credentials Credentials={};
        Credentials.ApiVersion=EOS_CONNECT_CREDENTIALS_API_LATEST;
        Credentials.Type=EOS_EExternalCredentialType::EOS_ECT_DEVICEID_ACCESS_TOKEN;
        EOS_Connect_UserLoginInfo Info={};
        Info.ApiVersion=EOS_CONNECT_USERLOGININFO_API_LATEST;
        Info.DisplayName=Name.Get();
        EOS_Connect_LoginOptions Options={};
        Options.ApiVersion=EOS_CONNECT_LOGIN_API_LATEST;
        Options.Credentials=&Credentials;
        Options.UserLoginInfo=&Info;
        auto Handle=Request->Handle;
        EOS_Connect_Login(Handle,&Options,Request.Release(),Logged);
    }
};
}
#endif
void RailDeviceLogin(URailOnline* Online,bool Host){
#if defined(RAIL_DEVICE)
    auto* Service=static_cast<FOnlineSubsystemEOS*>(IOnlineSubsystem::Get(TEXT("EOS")));
    if(Service&&Service->ConnectHandle){
        EOS_Connect_CreateDeviceIdOptions Options={};
        Options.ApiVersion=EOS_CONNECT_CREATEDEVICEID_API_LATEST;
        Options.DeviceModel=PLATFORM_ANDROID?"Android":"Windows";
        EOS_Connect_CreateDeviceId(Service->ConnectHandle,&Options,new FRailDeviceRequest{Online,Host,Service->ConnectHandle},FRailDeviceRequest::Created);
        return;
    }
#endif
    Online->DeviceDone(false,Host);
}
