"""Run the ignored WGC test with detailed static and moving 1080p sources.

Usage: python scripts/capture-fps-check.py <release-test-exe> [report.txt]
Opens a temporary test window; never connects to Discord or records the desktop.
"""
import os, sys, time, subprocess, pathlib, tkinter as tk

if len(sys.argv) > 1 and sys.argv[1] == '--source':
    mode = sys.argv[2]
    root = tk.Tk()
    root.title('Noctacord Capture Check ' + mode)
    root.overrideredirect(True)
    root.geometry('1920x1080+0+0')
    canvas = tk.Canvas(root, bg='#172a40', highlightthickness=0)
    canvas.pack(fill='both', expand=True)
    # Moving detailed texture, much harder to encode than a single rectangle.
    image = tk.PhotoImage(width=1920, height=1080)
    import random
    rng = random.Random(42)
    for y in range(0,1080,8):
        row = ' '.join('#%02x%02x%02x' % (rng.randrange(32,200),rng.randrange(48,200),rng.randrange(32,160)) for _ in range(240))
        for dy in range(8):
            image.put('{' + ' '.join(c for c in row.split() for _ in range(8)) + '}', to=(0,y+dy))
    item = canvas.create_image(0,0,image=image,anchor='nw')
    next_item = canvas.create_image(1920,0,image=image,anchor='nw')
    n = [0]
    def tick():
        n[0] += 1
        x = -(n[0]*7 % 1920)
        canvas.coords(item, x, 0)
        canvas.coords(next_item, x + 1920, 0)
        root.after(7,tick)
    if mode == 'motion': tick()
    root.after(30000,root.destroy)
    root.mainloop()
else:
    exe = sys.argv[1]
    logs = []
    code = 0
    for mode in ['static','motion']:
        source = subprocess.Popen([sys.executable,__file__,'--source',mode])
        try:
            time.sleep(3)
            env = dict(os.environ,RUSTCORD_CAPTURE_TEST_WINDOW='Noctacord Capture Check '+mode,RUSTCORD_CAPTURE_TEST_FULL_HD='1')
            run = subprocess.run([exe,'real_window_capture_rate','--ignored','--nocapture','--test-threads=1'],env=env,capture_output=True,text=True,encoding='utf-8',errors='replace',timeout=35)
            logs.append(mode+'\n'+run.stdout+run.stderr)
            print(logs[-1],flush=True)
            code |= run.returncode
        finally:
            source.terminate()
            source.wait(timeout=5)
    pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else 'dist/qa-capture-current.txt').write_text('\n'.join(logs),encoding='utf-8')
    sys.exit(code)
