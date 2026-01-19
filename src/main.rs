fn main() {
    println!("Hello, world!");
}
use windows::{
    core::*,
    Win32::Foundation::*,
    Win32::Graphics::Direct3D::*,
    Win32::Graphics::Direct3D11::*,
    Win32::Graphics::Dxgi::*,
    Win32::Graphics::Dxgi::Common::*,
    Win32::System::LibraryLoader::GetModuleHandleA,
    Win32::UI::WindowsAndMessaging::*,
    Win32::UI::Input::KeyboardAndMouse::*,
    Win32::System::Threading::*,
    Win32::UI::HiDpi::*,
    Win32::Graphics::DirectComposition::*,
};
use std::time::Instant;

fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetPriorityClass(GetCurrentProcess(), REALTIME_PRIORITY_CLASS);
        let screen_width = GetSystemMetrics(SM_CXSCREEN);
        let screen_height = GetSystemMetrics(SM_CYSCREEN);

        let instance_module = GetModuleHandleA(PCSTR::null())?;
        let instance: HINSTANCE = instance_module.into();
        let class_name = s!("RustBFI_Final");

        let wc = WNDCLASSEXA {
            cbSize: std::mem::size_of::<WNDCLASSEXA>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: class_name,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassExA(&wc);

      
        let hwnd = CreateWindowExA(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE,
            class_name,
            s!("BFI Overlay"),
            WS_POPUP,
            0, 0,
            screen_width,
            screen_height,
            None, None, 
            Some(instance), 
            None,
        )?;

        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;

        let device = device.unwrap();
        let context = context.unwrap();
        let dxgi_device: IDXGIDevice = device.cast()?;
        let adapter = dxgi_device.GetAdapter()?;
        let factory: IDXGIFactory2 = adapter.GetParent()?;

        let swap_chain_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: screen_width as u32,
            Height: screen_height as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: BOOL(0),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2, 
            Scaling: DXGI_SCALING_STRETCH, 
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
        };

        let swap_chain = factory.CreateSwapChainForComposition(
            &device,
            &swap_chain_desc,
            None,
        )?;

        let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
        let target: IDCompositionTarget = dcomp_device.CreateTargetForHwnd(hwnd, true)?;
        let visual: IDCompositionVisual = dcomp_device.CreateVisual()?;
        
        visual.SetContent(&swap_chain)?;
        target.SetRoot(&visual)?;
        dcomp_device.Commit()?;

    
        let current_style = GetWindowLongA(hwnd, GWL_EXSTYLE);
        SetWindowLongA(hwnd, GWL_EXSTYLE, current_style | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as i32);
        
       
        SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA)?;

        let swap_chain2: IDXGISwapChain2 = swap_chain.cast()?;
        swap_chain2.SetMaximumFrameLatency(1)?;
        let frame_latency_waitable_object = swap_chain2.GetFrameLatencyWaitableObject();

        let back_buffer: ID3D11Texture2D = swap_chain.GetBuffer(0)?;
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        device.CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))?;
        let rtv = rtv.unwrap();

        let _ = ShowWindow(hwnd, SW_SHOW);
        println!("---------------------------------------------------");
        println!("CONTROLS:");
        println!("  LEFT / RIGHT : Phase Sync");
        println!("  UP   / DOWN  : Brightness");
        println!("---------------------------------------------------");

        let mut msg = MSG::default();
        let mut cycle_index: u32 = 0;
        let mut phase_offset: u32 = 0;
        let mut cycle_length: u32 = 3; 

        let mut last_time = Instant::now();
        let mut frames_counted = 0;

        loop {
            while PeekMessageA(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { return Ok(()); }
                let _ = TranslateMessage(&msg);
                DispatchMessageA(&msg);
            }

            WaitForSingleObjectEx(frame_latency_waitable_object, 1000, true);


            if GetAsyncKeyState(VK_RIGHT.0 as i32) as i16 & 1 != 0 {
                phase_offset = phase_offset.wrapping_add(1);
            }
            if GetAsyncKeyState(VK_LEFT.0 as i32) as i16 & 1 != 0 {
                phase_offset = phase_offset.wrapping_sub(1);
            }
            if GetAsyncKeyState(VK_UP.0 as i32) as i16 & 1 != 0 {
                cycle_length += 1;
                println!("Cycle Length: {}", cycle_length);
            }
            if GetAsyncKeyState(VK_DOWN.0 as i32) as i16 & 1 != 0 {
                if cycle_length > 2 { cycle_length -= 1; }
                println!("Cycle Length: {}", cycle_length);
            }

            let current_pos = (cycle_index + phase_offset) % cycle_length;
            let is_black_frame = current_pos == (cycle_length - 1);

            let color = if is_black_frame {
                [0.0, 0.0, 0.0, 1.0] 
            } else {
                [0.0, 0.0, 0.0, 0.0] 
            };

            context.ClearRenderTargetView(&rtv, &color);
            swap_chain.Present(1, DXGI_PRESENT(0)).ok()?;

            cycle_index = cycle_index.wrapping_add(1);
            frames_counted += 1;
            
            if frames_counted >= 240 {
                let elapsed = last_time.elapsed();
                if elapsed.as_secs() >= 1 {
                    let fps = frames_counted as f64 / elapsed.as_secs_f64();
                    println!("FPS: {:.2}", fps);
                    if fps < 230.0 {
                         println!("WARNING: Low FPS.");
                    }
                    frames_counted = 0;
                    last_time = Instant::now();
                }
            }
        }
    }
}

extern "system" fn wnd_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            // HTTRANSPARENT + WS_EX_LAYERED ensures click-through
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            _ => DefWindowProcA(window, message, wparam, lparam),
        }
    }
}