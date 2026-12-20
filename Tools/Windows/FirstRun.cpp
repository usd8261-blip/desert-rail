// Static CRT: this program must run before any VC++ redistributable is installed.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <shellapi.h>
#include <commctrl.h>
#include <winhttp.h>
#include <wincrypt.h>
#include <objbase.h>
#include <atomic>
#include <string>
#include <thread>
#include <vector>
#pragma comment(lib,"winhttp.lib")
#pragma comment(lib,"comctl32.lib")
#pragma comment(lib,"crypt32.lib")
#pragma comment(lib,"version.lib")
#pragma comment(lib,"shell32.lib")
#pragma comment(lib,"user32.lib")
#pragma comment(lib,"ole32.lib")
#pragma comment(linker,"/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='amd64' publicKeyToken='6595b64144ccf1df' language='*'\"")

using std::wstring;
constexpr auto title=L"Пыльный перегон";
constexpr auto vcFile=L"\\vc_redist.x64.exe";
constexpr auto dxFile=L"\\UE4PrereqSetup_x64.exe";
// Pin the exact Microsoft-signed x64 release. Never run a redirect or an unverified download.
constexpr auto host=L"download.visualstudio.microsoft.com";
constexpr auto url=L"/download/pr/c5d455ba-0384-409f-a5c4-c8faba4b0205/7ACA0477C32519E54D888102ECF02495C8C05F83D61858A73BF75958DDC29835/VC_redist.x64.exe";
constexpr auto remoteHash=L"7ACA0477C32519E54D888102ECF02495C8C05F83D61858A73BF75958DDC29835";
constexpr auto localHash=L"CC0FF0EB1DC3F5188AE6300FAEF32BF5BEEBA4BDD6E8E445A9184072096B713B";
constexpr auto epicHash=L"145F4E4D11E76A2612DB5FFBFAE8F9AB8E4385FF7660802FFD2F473C9DCB2A0D";
constexpr DWORD remoteBytes=18863152;

struct File {
    HANDLE h;
    explicit File(HANDLE value):h(value){}
    File(const File&)=delete;
    ~File(){if(h!=INVALID_HANDLE_VALUE)CloseHandle(h);}
    bool matches(const wchar_t* expected)const {
        LARGE_INTEGER size{};
        if(h==INVALID_HANDLE_VALUE||!GetFileSizeEx(h,&size)||size.QuadPart<=0||size.QuadPart>64*1024*1024)return false;
        std::vector<BYTE> bytes(size.LowPart);
        DWORD read=0,len=32;
        BYTE hash[32];
        if(!ReadFile(h,bytes.data(),size.LowPart,&read,nullptr)||read!=size.LowPart||
           !CryptHashCertificate2(L"SHA256",0,nullptr,bytes.data(),read,hash,&len)||len!=32)return false;
        wchar_t actual[65]{};
        for(int i=0;i<32;++i)swprintf_s(actual+2*i,3,L"%02X",unsigned(hash[i]));
        return wcscmp(actual,expected)==0;
    }
};
static File lockFile(const wstring& path){
    return File(CreateFileW(path.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,FILE_ATTRIBUTE_NORMAL,nullptr));
}
static bool library(const wchar_t* name,bool checkVersion=false){
    HMODULE mod=LoadLibraryExW(name,nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32);
    if(!mod)return false;
    wchar_t file[MAX_PATH]{};
    DWORD n=GetModuleFileNameW(mod,file,MAX_PATH);
    FreeLibrary(mod);
    if(!checkVersion)return true;
    if(!n||n>=MAX_PATH)return false;
    DWORD size=GetFileVersionInfoSizeW(file,nullptr);
    if(!size)return false;
    std::vector<BYTE> data(size);
    VS_FIXEDFILEINFO* info=nullptr;
    UINT length=0;
    if(!GetFileVersionInfoW(file,0,size,data.data())||
       !VerQueryValueW(data.data(),L"\\",reinterpret_cast<void**>(&info),&length)||length<sizeof(*info))return false;
    return info->dwFileVersionMS>MAKELONG(44,14)||
          (info->dwFileVersionMS==MAKELONG(44,14)&&HIWORD(info->dwFileVersionLS)>=35211);
}
static bool hasVC(){
    return library(L"msvcp140.dll",true)&&library(L"vcruntime140.dll",true)&&library(L"vcruntime140_1.dll",true);
}
static bool hasDX(){
    return library(L"X3DAudio1_7.dll")&&library(L"XAPOFX1_5.dll")&&library(L"D3DCompiler_43.dll")&&library(L"XInput1_3.dll");
}
struct Internet {
    HINTERNET h;
    ~Internet(){if(h)WinHttpCloseHandle(h);}
};
struct Download {
    wstring dir,path;
    std::atomic<int> progress{0};
    std::atomic<bool> cancel{false},done{false};
    bool ok=false;
    std::thread worker;
    ~Download(){
        if(worker.joinable())worker.join();
        if(!path.empty())DeleteFileW(path.c_str());
        if(!dir.empty())RemoveDirectoryW(dir.c_str());
    }
    bool fetch(){
        wchar_t temp[MAX_PATH]{},suffix[40]{};
        GUID guid{};
        DWORD n=GetTempPathW(MAX_PATH,temp);
        if(!n||n>=MAX_PATH||FAILED(CoCreateGuid(&guid))||!StringFromGUID2(guid,suffix,40))return false;
        wstring unique=wstring(temp)+L"DesertRail-"+suffix;
        if(!CreateDirectoryW(unique.c_str(),nullptr))return false;
        dir=unique;path=dir+vcFile;
        File output(CreateFileW(path.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr));
        if(output.h==INVALID_HANDLE_VALUE)return false;
        Internet session{WinHttpOpen(L"DesertRail/FirstRun",WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,nullptr,nullptr,0)};
        if(!session.h||!WinHttpSetTimeouts(session.h,5000,6000,8000,10000))return false;
        Internet connection{WinHttpConnect(session.h,host,INTERNET_DEFAULT_HTTPS_PORT,0)};
        if(!connection.h)return false;
        Internet req{WinHttpOpenRequest(connection.h,L"GET",url,nullptr,nullptr,nullptr,WINHTTP_FLAG_SECURE)};
        DWORD policy=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if(!req.h||!WinHttpSetOption(req.h,WINHTTP_OPTION_REDIRECT_POLICY,&policy,sizeof(policy))||
           !WinHttpSendRequest(req.h,nullptr,0,nullptr,0,0,0)||!WinHttpReceiveResponse(req.h,nullptr))return false;
        DWORD status=0,size=sizeof(status);
        if(!WinHttpQueryHeaders(req.h,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,nullptr,&status,&size,nullptr)||status!=200)return false;
        BYTE buffer[65536];
        DWORD total=0;
        ULONGLONG start=GetTickCount64();
        while(!cancel&&GetTickCount64()-start<120000){
            DWORD received=0,written=0;
            if(!WinHttpReadData(req.h,buffer,sizeof(buffer),&received))return false;
            if(!received)return total==remoteBytes;
            if(received>remoteBytes-total||!WriteFile(output.h,buffer,received,&written,nullptr)||written!=received)return false;
            total+=received;progress=int(total*100/remoteBytes);
        }
        return false;
    }
    static HRESULT CALLBACK dialog(HWND window,UINT msg,WPARAM,LPARAM,LONG_PTR ctx){
        auto& self=*reinterpret_cast<Download*>(ctx);
        if(msg==TDN_CREATED){
            self.worker=std::thread([&self]{self.ok=self.fetch();self.done=true;});
        }else if(msg==TDN_TIMER){
            SendMessageW(window,TDM_SET_PROGRESS_BAR_POS,self.progress.load(),0);
            if(self.done)SendMessageW(window,TDM_CLICK_BUTTON,IDCANCEL,0);
        }else if(msg==TDN_BUTTON_CLICKED&&!self.done){
            self.cancel=true;
        }
        return S_OK;
    }
    bool run(){
        TASKDIALOGCONFIG c{};
        c.cbSize=sizeof(c);
        c.dwFlags=TDF_SHOW_PROGRESS_BAR|TDF_CALLBACK_TIMER|TDF_ALLOW_DIALOG_CANCELLATION;
        c.dwCommonButtons=TDCBF_CANCEL_BUTTON;
        c.pszWindowTitle=title;
        c.pszMainInstruction=L"Подготовка к первому запуску";
        c.pszContent=L"Загружаем Visual C++ x64 с сайта Microsoft (18 МБ). Если связи нет, используем установщик из игры.";
        c.pfCallback=dialog;c.lpCallbackData=reinterpret_cast<LONG_PTR>(this);
        TaskDialogIndirect(&c,nullptr,nullptr,nullptr);
        if(worker.joinable())worker.join();
        return ok&&!cancel;
    }
};
static int error(const wchar_t* text){
    MessageBoxW(nullptr,text,title,MB_OK|MB_ICONWARNING);
    return 1;
}
static bool install(const wstring& path,const wchar_t* hash,bool (*ready)()){
    // Deny writes and replacement until the verified installer has exited.
    File setup=lockFile(path);
    if(!setup.matches(hash)){
        error(L"Установщик отсутствует или повреждён. Распакуй полный архив игры заново.");
        return false;
    }
    SHELLEXECUTEINFOW s{};
    s.cbSize=sizeof(s);s.fMask=SEE_MASK_NOCLOSEPROCESS|SEE_MASK_NOASYNC|SEE_MASK_FLAG_NO_UI;
    s.lpFile=path.c_str();s.lpParameters=L"/install /norestart";s.nShow=SW_SHOWNORMAL;
    wstring directory=path.substr(0,path.find_last_of(L'\\'));
    s.lpDirectory=directory.c_str();
    if(!ShellExecuteExW(&s)||!s.hProcess){
        if(GetLastError()!=ERROR_CANCELLED)error(L"Windows не смогла открыть установщик. Проверь разрешения и повтори запуск.");
        return false;
    }
    File process(s.hProcess);
    WaitForSingleObject(process.h,INFINITE);
    DWORD code=0;
    if(!GetExitCodeProcess(process.h,&code))return false;
    if(code==3010||code==1641){
        MessageBoxW(nullptr,L"Установка завершена. Перезагрузи компьютер и снова открой игру.",title,MB_OK);
        return false;
    }
    if(ready())return true;
    if(code!=1602&&code!=ERROR_CANCELLED){
        wstring msg=L"Компоненты ещё не готовы. Запусти игру повторно и выбери установку или восстановление.\n\nКод установщика "+std::to_wstring(code);
        error(msg.c_str());
    }
    return false;
}
static int launch(const wstring& game,const wchar_t* args){
    wstring command=L"\""+game+L"\" "+args;
    wstring directory=game.substr(0,game.find_last_of(L'\\'));
    STARTUPINFOW start{};start.cb=sizeof(start);
    PROCESS_INFORMATION process{};
    if(!CreateProcessW(game.c_str(),command.data(),nullptr,nullptr,FALSE,0,nullptr,directory.c_str(),&start,&process))
        return error(L"Не удалось запустить игру. Убедись, что весь архив распакован в одну папку.");
    CloseHandle(process.hThread);
    File child(process.hProcess);
    WaitForSingleObject(child.h,INFINITE);
    DWORD result=1;
    GetExitCodeProcess(child.h,&result);
    return int(result);
}
int WINAPI wWinMain(HINSTANCE,HINSTANCE,PWSTR args,int){
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    wchar_t exe[32768]{};
    if(!GetModuleFileNameW(nullptr,exe,32768))return 1;
    wstring root=exe;root.resize(root.find_last_of(L'\\'));
    const auto bin=root+L"\\DesertRail\\Binaries\\Win64\\";
    auto game=bin+L"DesertRail-Win64-Shipping.exe";
    if(GetFileAttributesW(game.c_str())==INVALID_FILE_ATTRIBUTES)game=bin+L"DesertRail.exe";
    const auto setup=root+L"\\Engine\\Extras\\Redist\\en-us";
    if(!wcscmp(args,L"--rail-check-packages")){
        return lockFile(setup+dxFile).matches(epicHash)&&lockFile(setup+vcFile).matches(localHash)?0:2;
    }
    if(!wcscmp(args,L"--rail-check-download")){
        Download d;
        return d.fetch()&&lockFile(d.path).matches(remoteHash)?0:3;
    }
    if(!wcscmp(args,L"--rail-check-system"))return (hasVC()?0:4)|(hasDX()?0:8);
    if(GetFileAttributesW(game.c_str())==INVALID_FILE_ATTRIBUTES||
       GetFileAttributesW((root+L"\\DesertRail\\Content\\Paks\\DesertRail-WindowsNoEditor.pak").c_str())==INVALID_FILE_ATTRIBUTES)
        return error(L"Сначала распакуй весь архив. Рядом с DesertRail.exe должны быть папки DesertRail и Engine.");
    if(!hasDX()||!hasVC()){
        const bool dx=!hasDX(),vc=!hasVC();
        wstring text=L"Для игры нужны следующие компоненты.\n";
        if(dx)text+=L"\n• DirectX из пакета Epic Games";
        if(vc)text+=L"\n• Microsoft Visual C++ x64";
        text+=L"\n\nПодготовить их и запустить игру? Установщики могут запросить подтверждение Windows.";
        if(MessageBoxW(nullptr,text.c_str(),title,MB_YESNO|MB_ICONINFORMATION)!=IDYES)return 0;
        if(dx&&!install(setup+dxFile,epicHash,hasDX))return 1;
        if(!hasVC()){
            Download d;
            const bool online=d.run()&&lockFile(d.path).matches(remoteHash);
            if(d.cancel)return 0;
            if(!install(online?d.path:setup+vcFile,online?remoteHash:localHash,hasVC))return 1;
        }
    }
    return launch(game,args);
}
