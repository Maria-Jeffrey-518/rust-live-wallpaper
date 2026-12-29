use windows::core::{implement, BSTR, Interface, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Multithread, ID3D11Texture2D,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine,
    IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl,
    MFCreateAttributes, MFCreateDXGIDeviceManager, MFVideoNormalizedRect, MFARGB,
    MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER, MF_MEDIA_ENGINE_EVENT_CANPLAY,
    MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

#[implement(IMFMediaEngineNotify)]
struct MediaEngineCallback;

impl IMFMediaEngineNotify_Impl for MediaEngineCallback_Impl {
    fn EventNotify(&self, event: u32, _param1: usize, _param2: u32) -> Result<()> {
        let _ = (
            event == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32,
            event == MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32,
            event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32,
        );
        Ok(())
    }
}

pub struct VideoPlayer {
    hwnd: HWND,
    engine: IMFMediaEngine,
    swap_chain: IDXGISwapChain1,
    _dxgi_manager: IMFDXGIDeviceManager,
    _d3d_device: ID3D11Device,
    has_source: bool,
    manual_paused: bool,
    auto_paused: bool,
    last_pts: i64,
}

impl VideoPlayer {
    pub fn new(hwnd: HWND) -> Result<Self> {
        unsafe {
            let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
            let mut d3d_device: Option<ID3D11Device> = None;

            let primary_hr = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            );
            if primary_hr.is_err() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    None,
                )?;
            }
            let d3d_device = d3d_device.unwrap();

            if let Ok(mt) = d3d_device.cast::<ID3D11Multithread>() {
                let _ = mt.SetMultithreadProtected(true);
            }

            let mut rect = RECT::default();
            let _ = GetClientRect(hwnd, &mut rect);
            let width = (rect.right - rect.left).max(1) as u32;
            let height = (rect.bottom - rect.top).max(1) as u32;

            let factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let dxgi_device: IDXGIDevice = d3d_device.cast()?;
            let swap_chain = factory.CreateSwapChainForHwnd(&dxgi_device, hwnd, &desc, None, None)?;

            let mut reset_token: u32 = 0;
            let mut dxgi_manager: Option<IMFDXGIDeviceManager> = None;
            MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_manager)?;
            let dxgi_manager = dxgi_manager.unwrap();
            dxgi_manager.ResetDevice(&d3d_device, reset_token)?;

            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 4)?;
            let attrs = attrs.unwrap();

            let callback: IMFMediaEngineNotify = MediaEngineCallback.into();
            attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &callback)?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &dxgi_manager)?;
            attrs.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;

            let class_factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = class_factory.CreateInstance(0, &attrs)?;

            engine.SetMuted(true)?;
            engine.SetLoop(true)?;

            Ok(Self {
                hwnd,
                engine,
                swap_chain,
                _dxgi_manager: dxgi_manager,
                _d3d_device: d3d_device,
                has_source: false,
                manual_paused: false,
                auto_paused: false,
                last_pts: i64::MIN,
            })
        }
    }

    pub fn load_and_play(&mut self, path: &str) -> Result<()> {
        unsafe {
            let source = BSTR::from(path);
            self.engine.SetSource(&source)?;
            self.engine.SetMuted(true)?;
            self.engine.SetLoop(true)?;
            self.has_source = true;
            self.last_pts = i64::MIN;
            if !self.manual_paused && !self.auto_paused {
                self.engine.Play()?;
            }
            Ok(())
        }
    }

    pub fn is_manually_paused(&self) -> bool {
        self.manual_paused
    }

    pub fn toggle_manual_pause(&mut self) -> bool {
        self.manual_paused = !self.manual_paused;
        self.sync_playback_state();
        self.manual_paused
    }

    pub fn set_auto_paused(&mut self, should_pause: bool) {
        if self.auto_paused != should_pause {
            self.auto_paused = should_pause;
            self.sync_playback_state();
        }
    }

    fn sync_playback_state(&self) {
        if !self.has_source {
            return;
        }
        unsafe {
            if self.manual_paused || self.auto_paused {
                let _ = self.engine.Pause();
            } else {
                let _ = self.engine.Play();
            }
        }
    }

    pub fn render_frame(&mut self) {
        if !self.has_source || self.manual_paused || self.auto_paused {
            return;
        }

        unsafe {
            if !self.engine.HasVideo().as_bool() {
                return;
            }

            let pts = match self.engine.OnVideoStreamTick() {
                Ok(p) => p,
                Err(_) => return,
            };
            if pts == self.last_pts {
                return;
            }
            self.last_pts = pts;

            let backbuffer: ID3D11Texture2D = match self.swap_chain.GetBuffer(0) {
                Ok(tex) => tex,
                Err(_) => return,
            };

            let mut dst = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut dst);
            let src = MFVideoNormalizedRect {
                left: 0.0,
                top: 0.0,
                right: 1.0,
                bottom: 1.0,
            };
            let border = MFARGB {
                rgbBlue: 0,
                rgbGreen: 0,
                rgbRed: 0,
                rgbAlpha: 255,
            };

            if self
                .engine
                .TransferVideoFrame(&backbuffer, Some(&src), &dst, Some(&border))
                .is_ok()
            {
                let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            }
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Shutdown();
        }
    }
}
