/**
 * Рисование осциллограммы. Кадр: 64 точки (−1..1), приходит каждые 32 мс.
 * `trace` рисует саму форму волны, `bars` и `ribbon` ленту громкости за последние секунды.
 */
export class Scope {
  frame = new Float32Array(64)
  shown = new Float32Array(64)
  levels = new Float32Array(240)
  gain = 6
  calm = 1

  push(points) {
    this.frame.set(points.slice(0, 64))
    let peak = 0
    for (const p of points) peak = Math.max(peak, Math.abs(p))
    // микрофоны сильно различаются по громкости: подстраиваем усиление под голос, но не раздуваем тишину
    const wanted = Math.min(14, 0.85 / Math.max(peak, 0.02))
    this.gain += (wanted - this.gain) * (wanted < this.gain ? 0.5 : 0.015)
    this.levels.copyWithin(0, 1)
    this.levels[this.levels.length - 1] = Math.min(1, peak * this.gain)
  }

  reset() {
    this.frame.fill(0)
    this.shown.fill(0)
    this.levels.fill(0)
    this.gain = 6
  }

  draw(canvas, kind, color, accent) {
    const ratio = window.devicePixelRatio || 1
    const w = canvas.clientWidth
    const h = canvas.clientHeight
    if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
      canvas.width = Math.round(w * ratio)
      canvas.height = Math.round(h * ratio)
    }
    const g = canvas.getContext('2d')
    g.setTransform(ratio, 0, 0, ratio, 0, 0)
    g.clearRect(0, 0, w, h)
    this[kind](g, w, h, color, accent)
  }

  trace(g, w, h, color, accent) {
    const n = this.shown.length
    for (let i = 0; i < n; i++) this.shown[i] += (this.frame[i] - this.shown[i]) * 0.45
    const paint = g.createLinearGradient(0, 0, w, 0)
    paint.addColorStop(0, color)
    paint.addColorStop(0.5, accent)
    paint.addColorStop(1, color)
    g.strokeStyle = paint
    g.lineWidth = 2
    g.lineJoin = g.lineCap = 'round'
    g.beginPath()
    let px = 0
    let py = h / 2
    g.moveTo(px, py)
    for (let i = 0; i < n; i++) {
      const x = ((i + 1) / (n + 1)) * w
      // к краям линия успокаивается
      const edge = Math.sin((Math.PI * (i + 1)) / (n + 1))
      const v = Math.max(-1, Math.min(1, this.shown[i] * this.gain)) * edge
      const y = h / 2 - v * (h / 2 - 2)
      g.quadraticCurveTo(px, py, (px + x) / 2, (py + y) / 2)
      px = x
      py = y
    }
    g.lineTo(w, h / 2)
    g.stroke()
  }

  bars(g, w, h, color, accent) {
    const step = 6
    const n = Math.floor((w + 3) / step)
    for (let i = 0; i < n; i++) {
      // громкость расходится от центра к краям
      const age = Math.round(Math.abs(i - (n - 1) / 2) * 1.6)
      const v = this.levels[this.levels.length - 1 - age]
      const bar = Math.max(3, v * h * (1 - age / (n * 1.6)))
      g.fillStyle = v > 0.12 ? accent : color
      g.beginPath()
      g.roundRect(i * step, (h - bar) / 2, 3, bar, 1.5)
      g.fill()
    }
  }

  ribbon(g, w, h, color, accent) {
    const step = 4
    const n = Math.floor(w / step)
    for (let i = 0; i < n; i++) {
      const age = n - 1 - i
      const v = age < this.levels.length ? this.levels[this.levels.length - 1 - age] : 0
      const bar = Math.max(2, v * h)
      g.globalAlpha = Math.min(1, 0.25 + i / n)
      g.fillStyle = v > 0.12 ? accent : color
      g.fillRect(i * step, (h - bar) / 2, 2, bar)
    }
    g.globalAlpha = 1
  }
}

/** Похожий на речь сигнал для предпросмотра в настройках. */
export function fakeSpeech(t) {
  const syllable = Math.max(0, Math.sin(t * 5.1)) * (0.55 + 0.45 * Math.sin(t * 1.3))
  return Array.from({ length: 64 }, (_, i) => {
    const x = i / 64
    return 0.12 * syllable * (Math.sin(x * 38 + t * 17) + 0.6 * Math.sin(x * 83 - t * 29) + 0.25 * Math.sin(x * 151 + t * 41))
  })
}
