// Audio graph: <audio> -> analyser (visualizer) -> gain (volume) -> speakers.
// Volume is applied after the analyser so the bars do not shrink when you turn it down.
let ctx, analyser, gain, data, raf, media;
let color = '#4cd98a';
const readColor = () => {
  color = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || color;
};
readColor(); // theme.js has already set the accent
document.addEventListener('themechange', readColor);

export function initAudio(audio) {
  media = audio;
  try {
    ctx = new AudioContext();
    analyser = ctx.createAnalyser();
    analyser.fftSize = 128;
    gain = ctx.createGain();
    ctx.createMediaElementSource(audio).connect(analyser);
    analyser.connect(gain);
    gain.connect(ctx.destination);
    data = new Uint8Array(analyser.frequencyBinCount);
  } catch (e) {
    console.error('Audio graph unavailable, using plain volume:', e);
    ctx = analyser = gain = null;
  }
}

// v: 0..1 (linear gain)
export function setVolume(v) {
  if (gain) gain.gain.value = v;
  else if (media) media.volume = v;
}

export function resumeAudio() {
  if (ctx && ctx.state === 'suspended') ctx.resume();
}

// Frequency bars drawn from the analyser
export function startVisualizer(canvas) {
  if (!analyser) return;
  resumeAudio();

  const g = canvas.getContext('2d');
  readColor();
  const BARS = 32,
    GAP = 3;

  cancelAnimationFrame(raf);
  (function draw() {
    raf = requestAnimationFrame(draw);
    const w = canvas.clientWidth,
      h = canvas.clientHeight;
    if (!w || !h) return; // hidden (narrow layout)
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    analyser.getByteFrequencyData(data);
    g.clearRect(0, 0, w, h);
    g.fillStyle = color;
    const bw = w / BARS;
    for (let i = 0; i < BARS; i++) {
      const bh = (data[i] / 255) * h;
      g.fillRect(i * bw + GAP / 2, h - bh, bw - GAP, bh);
    }
  })();
}
