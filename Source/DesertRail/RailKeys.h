#pragma once
#include "CoreMinimal.h"

// Preserve the original twelve indices for migration of 2.0.0 settings.
namespace RailKey {
enum Action {
    Forward,
    Back,
    Left,
    Right,
    Use,
    Jump,
    View,
    Bag,
    Torch,
    Radio,
    Reverse,
    Build,
    Sprint,
    Shoot,
    Eat,
    Drink,
    Map,
    Lights,
    Horn,
    Manage,
    Switch,
    Furniture,
    Door,
    Paint,
    Roof,
    MoveL,
    MoveR,
    MoveF,
    MoveB,
    Yaw,
    Pitch,
    Roll,
    Dismantle,
    Voice,
    Host,
    Leave,
    Join,
    Help,
    Crew,Emote,Chat,Mark,
    Count
};
struct FBinding { int Code; const TCHAR* Name; };
static const FBinding Bindings[]={
    {87,TEXT("Вперёд / тяга")},
    {83,TEXT("Назад / тормоз")},
    {65,TEXT("Влево")},
    {68,TEXT("Вправо")},
    {69,TEXT("Действие / выйти из кабины")},
    {32,TEXT("Прыжок")},
    {67,TEXT("Камера машиниста")},
    {73,TEXT("Рюкзак")},
    {70,TEXT("Карманный фонарь")},
    {84,TEXT("Радио")},
    {86,TEXT("Реверс после остановки")},
    {66,TEXT("Верстак у паровоза")},
    {16,TEXT("Бег")},
    {1,TEXT("Выстрел")},
    {49,TEXT("Поесть")},
    {50,TEXT("Выпить воды")},
    {77,TEXT("Карта маршрута")},
    {76,TEXT("Освещение поезда")},
    {72,TEXT("Гудок")},
    {82,TEXT("Обслуживание и состав")},
    {81,TEXT("Следующая стрелка")},
    {71,TEXT("Изготовить мебель")},
    {79,TEXT("Открыть / закрыть дверь")},
    {80,TEXT("Покрасить вагон")},
    {88,TEXT("Подняться на крышу")},
    {37,TEXT("Мебель влево")},
    {39,TEXT("Мебель вправо")},
    {38,TEXT("Мебель вперёд")},
    {40,TEXT("Мебель назад")},
    {90,TEXT("Поворот вокруг оси Z")},
    {89,TEXT("Поворот вокруг оси Y")},
    {85,TEXT("Поворот вокруг оси X")},
    {46,TEXT("Разобрать мебель")},
    {75,TEXT("Голосовой чат · удерживать")},
    {117,TEXT("Открыть рейс для друзей")},
    {119,TEXT("Выйти из сети")},
    {120,TEXT("Подключиться из главного меню")},
    {112,TEXT("Справка и назначение клавиш")},
    {113,TEXT("Экипаж и параметры рейса")},
    {114,TEXT("Колесо жестов")},
    {13,TEXT("Чат экипажа")},
    {4,TEXT("Отметить цель")},
};
static_assert(UE_ARRAY_COUNT(Bindings)==Count,"Missing key description");
static const TCHAR* const Groups[]={TEXT("Пешком"),TEXT("Поезд"),TEXT("Вагон"),TEXT("Связь и меню")};
static const int Tabs[][14]={
    {Forward,Back,Left,Right,Sprint,Jump,Use,Shoot,Torch,Bag,Eat,Drink,Map,Count},
    {Forward,Back,Use,View,Reverse,Horn,Lights,Radio,Switch,Build,Manage,Count},
    {Door,Roof,Paint,Furniture,MoveF,MoveB,MoveL,MoveR,Yaw,Pitch,Roll,Dismantle,Count},
    {Voice,Host,Join,Leave,Help,Crew,Emote,Chat,Mark,Count}
};
inline bool Supported(int K){
    return K==1||K==2||(K>=4&&K<=6)||K==8||K==13||K==16||K==17||K==32||
        (K>=33&&K<=40)||K==45||K==46||(K>=48&&K<=57)||(K>=65&&K<=90)||
        (K>=96&&K<=105)||(K>=112&&K<=123&&K!=115)||K==190;
}
}

// Logical coordinates shared by drawing and pointer input.
struct FRailLayout {
    float Scale,W,H,X,Y,Width,Step;
    FRailLayout(float PixelsX,float PixelsY,int Page){
        Scale=FMath::Max(.01f,FMath::Min(PixelsX/1200.f,PixelsY/720.f));
        W=PixelsX/Scale; H=PixelsY/Scale;
        X=62;Y=(H-720)/2+208;Width=460;Step=48;
        if(Page==0){Y=(H-720)/2+287;Width=358;Step=52;}
        if(Page==5)Step=44;
        if(Page==3){Y=(H-720)/2+216;Width=390;Step=56;}
        if(Page==4){Y=(H-720)/2+144;Width=542;Step=43;}
        if(Page==12||Page==15){X=(W-884)/2;Width=884;Y=(H-720)/2+159;Step=35;}
        if(Page==8||Page==9){Step=70;Width=512;}
    }
    int Hit(float MX,float MY,int Count)const {
        return MX>=X&&MX<X+Width&&MY>=Y&&MY<Y+Step*Count?int((MY-Y)/Step):-1;
    }
};
