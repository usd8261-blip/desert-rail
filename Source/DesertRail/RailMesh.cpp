#include "RailMesh.h"
#include "RailBridge.h"
#include "LocalVertexFactory.h"
#include "Materials/MaterialInterface.h"
#include "SceneManagement.h"
#include "Engine/Engine.h"
#include "RHI.h"

// The scene buffer expires when the next tick starts. Copy the four tightly
// packed arrays once and hand their ownership to the render thread.
namespace
{
struct FRailPacket
{
    TArray<uint8> Bytes;
    uint32 End[4];
    explicit FRailPacket(const FRailFrame& F)
    {
        FMemory::Memcpy(End,F.End,sizeof(End));
        int32 N=End[3];
        Bytes.SetNumUninitialized(32*N);
        auto* D=Bytes.GetData();
        FMemory::Memcpy(D,F.Position,12*N);
        FMemory::Memcpy(D+12*N,F.Basis,8*N);
        FMemory::Memcpy(D+20*N,F.Colors,4*N);
        FMemory::Memcpy(D+24*N,F.UV,8*N);
    }
};
class FRailBuffer : public FVertexBuffer
{
public:
    FShaderResourceViewRHIRef SRV;
    void Allocate(uint32 Size,uint32 Unit,EPixelFormat Format)
    {
        FRHIResourceCreateInfo Info;
        VertexBufferRHI=RHICreateVertexBuffer(Size,BUF_Dynamic|BUF_ShaderResource,Info);
        SRV=RHICreateShaderResourceView(VertexBufferRHI,Unit,Format);
        InitResource();
    }
    void Write(const uint8* Data,uint32 Size)
    {
        void* Target=RHILockVertexBuffer(VertexBufferRHI,0,Size,RLM_WriteOnly);
        FMemory::Memcpy(Target,Data,Size);
        RHIUnlockVertexBuffer(VertexBufferRHI);
    }
    virtual void ReleaseRHI() override {SRV.SafeRelease(); FVertexBuffer::ReleaseRHI();}
};
class FRailProxy final : public FPrimitiveSceneProxy
{
    FLocalVertexFactory Factory;
    FMaterialRelevance Relevance;
    UMaterialInterface* Materials[4];
    FRailBuffer Positions,Basis,Colors,UV;
    FIndexBuffer Indices;
    uint32 Capacity=0,End[4]={};
    void Free()
    {
        if(!Capacity) return;
        Factory.ReleaseResource();
        Indices.ReleaseResource();
        Positions.ReleaseResource(); Basis.ReleaseResource(); Colors.ReleaseResource(); UV.ReleaseResource();
        Capacity=0;
    }
    void Allocate(uint32 N)
    {
        Free();
        Capacity=FMath::RoundUpToPowerOfTwo(N);
        Positions.Allocate(12*Capacity,4,PF_R32_FLOAT);
        Basis.Allocate(8*Capacity,4,PF_R8G8B8A8_SNORM);
        Colors.Allocate(4*Capacity,4,PF_R8G8B8A8);
        UV.Allocate(8*Capacity,8,PF_G32R32F);
        FRHIResourceCreateInfo Info;
        Indices.IndexBufferRHI=RHICreateIndexBuffer(4,4*Capacity,BUF_Static,Info);
        uint32* Id=(uint32*)RHILockIndexBuffer(Indices.IndexBufferRHI,0,4*Capacity,RLM_WriteOnly);
        for(uint32 I=0;I<Capacity;I++) Id[I]=I;
        RHIUnlockIndexBuffer(Indices.IndexBufferRHI);
        Indices.InitResource();
        FLocalVertexFactory::FDataType Data;
        Data.PositionComponent=FVertexStreamComponent(&Positions,0,12,VET_Float3);
        Data.NumTexCoords=1; Data.LightMapCoordinateIndex=0;
        Data.PositionComponentSRV=Positions.SRV;
        Data.TangentsSRV=Basis.SRV;
        Data.TextureCoordinatesSRV=UV.SRV;
        Data.ColorComponentsSRV=Colors.SRV;
        const auto Fetch=EVertexStreamUsage::ManualFetch;
        Data.TextureCoordinates.Add(FVertexStreamComponent(&UV,0,8,VET_Float2,Fetch));
        Data.LightMapCoordinateComponent=Data.TextureCoordinates[0];
        Data.TangentBasisComponents[0]=FVertexStreamComponent(&Basis,0,8,VET_PackedNormal,Fetch);
        Data.TangentBasisComponents[1]=FVertexStreamComponent(&Basis,4,8,VET_PackedNormal,Fetch);
        Data.ColorComponent=FVertexStreamComponent(&Colors,0,4,VET_Color,Fetch);
        Factory.SetData(Data);
        Factory.InitResource();
    }
public:
    explicit FRailProxy(URailMesh* Mesh):FPrimitiveSceneProxy(Mesh),
        Factory(GetScene().GetFeatureLevel(),"RailStream"),
        Relevance(Mesh->GetMaterialRelevance(GetScene().GetFeatureLevel()))
    {
        for(int I=0;I<4;I++) Materials[I]=Mesh->GetMaterial(I);
    }
    virtual ~FRailProxy(){Free();}
    virtual SIZE_T GetTypeHash() const override {static size_t Key;return reinterpret_cast<size_t>(&Key);}
    virtual uint32 GetMemoryFootprint() const override {return sizeof(*this)+GetAllocatedSize();}
    void Send(const FRailPacket& P)
    {
        FMemory::Memcpy(End,P.End,sizeof(End));
        uint32 N=End[3];
        if(N==0) return;
        if(N>Capacity) Allocate(N);
        auto* D=P.Bytes.GetData();
        Positions.Write(D,N*12); Basis.Write(D+12*N,N*8);
        Colors.Write(D+20*N,N*4); UV.Write(D+24*N,N*8);
    }
    virtual FPrimitiveViewRelevance GetViewRelevance(const FSceneView* V) const override
    {
        FPrimitiveViewRelevance R;
        R.bDrawRelevance=IsShown(V);
        R.bDynamicRelevance=true;
        R.bShadowRelevance=IsShadowCast(V);
        R.bRenderInMainPass=ShouldRenderInMainPass();
        Relevance.SetPrimitiveViewRelevance(R);
        return R;
    }
    virtual void GetDynamicMeshElements(const TArray<const FSceneView*>& Views,const FSceneViewFamily& Family,
        uint32 Mask,FMeshElementCollector& Collector) const override
    {
        if(!End[3]) return;
        for(int32 I=0;I<Views.Num();I++) if(Mask&(1<<I))
        {
            auto& Params=Collector.AllocateOneFrameResource<FDynamicPrimitiveUniformBuffer>();
            Params.Set(GetLocalToWorld(),GetLocalToWorld(),GetBounds(),GetLocalBounds(),true,false,false,false);
            uint32 First=0;
            for(int32 S=0;S<4;First=End[S++])
            {
                if(End[S]<=First || !Materials[S]) continue;
                // Water samples the planar capture. Never feed that surface back into it.
                if(S==1 && Views[I]->bIsSceneCapture && Views[I]->ViewMatrices.GetViewOrigin().Z<12048.f)continue;
                auto& Batch=Collector.AllocateMesh();
                Batch.VertexFactory=&Factory;
                Batch.MaterialRenderProxy=Materials[S]->GetRenderProxy();
                Batch.Type=PT_TriangleList;
                Batch.bDisableBackfaceCulling=true;
                Batch.CastShadow=S==0;
                Batch.DepthPriorityGroup=SDPG_World;
                auto& E=Batch.Elements[0];
                E.IndexBuffer=&Indices;
                E.FirstIndex=First;
                E.NumPrimitives=(End[S]-First)/3;
                E.MinVertexIndex=First;
                E.MaxVertexIndex=End[S]-1;
                E.PrimitiveUniformBufferResource=&Params.UniformBuffer;
                Collector.AddMesh(I,Batch);
            }
        }
    }
};
}
FPrimitiveSceneProxy* URailMesh::CreateSceneProxy(){return new FRailProxy(this);}
FBoxSphereBounds URailMesh::CalcBounds(const FTransform& T) const
{
    return FBoxSphereBounds(FBox(FVector(-1200000,-200000,-20000),FVector(1200000,200000,40000))).TransformBy(T);
}
void URailMesh::Upload(const FRailFrame& Frame)
{
    if(!SceneProxy || Frame.End[3]>16000000) return;
    auto* Proxy=static_cast<FRailProxy*>(SceneProxy);
    auto* Copy=new FRailPacket(Frame);
    ENQUEUE_RENDER_COMMAND(UploadRailMesh)([Proxy,Copy](FRHICommandListImmediate&){
        Proxy->Send(*Copy);
        delete Copy;
    });
}
