  /* =========================================================================
     SECTION 14: LOCAL-STORAGE SNAPSHOTS, MARKUP VIEWER & LLM BUNDLE EXPORT
     Zero-server implementation for GitHub Pages and offline use.
     ========================================================================= */
  const SNAP_STORAGE_KEY = 'urtext_studio_snapshots_v1';
  const SNAP_MAX_ITEMS = 20;
  let snapSeq = 0;

  function snapNextId() {
    snapSeq += 1;
    return `snap-${Date.now()}-${snapSeq}`;
  }

  function snapEscHtml(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function snapSafeJsonForScript(obj) {
    return JSON.stringify(obj, null, 2).replace(/<\//g, '<\\/');
  }

  function snapLoadAll() {
    try {
      if (typeof localStorage === 'undefined') return [];
      const raw = localStorage.getItem(SNAP_STORAGE_KEY);
      if (!raw) return [];
      const arr = JSON.parse(raw);
      return Array.isArray(arr) ? arr : [];
    } catch (_) {
      return [];
    }
  }

  function snapSaveAll(items) {
    try {
      if (typeof localStorage === 'undefined') return { ok: false, error: 'localStorage unavailable' };
      localStorage.setItem(SNAP_STORAGE_KEY, JSON.stringify(items));
      return { ok: true };
    } catch (e) {
      return { ok: false, error: (e && e.name === 'QuotaExceededError') ? 'Storage full — delete old snapshots first.' : String(e) };
    }
  }

  function snapBuildPrompt(snap) {
    const title = snap.scoreTitle || snap.presetId || 'Untitled Score';
    const pageLabel = `Page ${(snap.pageIdx || 0) + 1} of ${snap.totalPages || 1}`;
    const anns = Array.isArray(snap.annotations) ? snap.annotations : [];
    const lines = [
      `# Urtext Studio Engraving Review Request`,
      ``,
      `- **Score:** ${title}`,
      `- **Snapshot ID:** ${snap.id || 'unknown'}`,
      `- **Captured:** ${snap.createdAt || ''}`,
      `- **View:** ${pageLabel} | Measures: ${snap.measureCount != null ? snap.measureCount : '?'} | Transpose: ${snap.transpose || 0} | Zoom: ${snap.zoom || 1}x | Theme: ${snap.theme || 'cream'}`,
    ];
    if (snap.note && String(snap.note).trim()) {
      lines.push(``, `## Issue Summary`, String(snap.note).trim());
    }
    if (anns.length > 0) {
      lines.push(``, `## Marked-Up Annotations (${anns.length})`);
      anns.forEach((a, idx) => {
        const num = idx + 1;
        if (a.type === 'pin') {
          lines.push(`${num}. **[Pin @ (${Math.round(a.x * 100)}%, ${Math.round(a.y * 100)}%)]** ${a.label || '(no note)'}`);
        } else if (a.type === 'rect') {
          lines.push(`${num}. **[Box @ (${Math.round(a.x * 100)}%, ${Math.round(a.y * 100)}%) ${Math.round(a.w * 100)}%×${Math.round(a.h * 100)}%]** ${a.label || 'Highlighted region'}`);
        } else {
          lines.push(`${num}. **[Freehand mark, ${Array.isArray(a.points) ? a.points.length : 0} pts]** ${a.label || 'Circled/underlined area'}`);
        }
      });
    }
    if (snap.diagnostics && Array.isArray(snap.diagnostics) && snap.diagnostics.length > 0) {
      lines.push(``, `## Engraver Diagnostics (${snap.diagnostics.length})`);
      snap.diagnostics.slice(0, 20).forEach((d) => {
        lines.push(`- ${typeof d === 'string' ? d : JSON.stringify(d)}`);
      });
    }
    if (snap.dsl && String(snap.dsl).trim()) {
      lines.push(``, `## Urtext DSL Source`, '```text', String(snap.dsl).trim(), '```');
    }
    lines.push(
      ``,
      `## What to Help With`,
      `Inspect the embedded marked-up score image and JSON metadata above. Identify the root cause of each highlighted engraving or layout issue (spacing, beams, stems, ties, slurs, clefs, accidentals, or collisions), referencing the measure/voice/note index, and propose a minimal surgical fix.`
    );
    return lines.join('\n');
  }

  function snapBuildMarkedUpHtml(snap, compositeDataUrl) {
    const imgSrc = compositeDataUrl || snap.imageDataUrl || '';
    const promptText = snapBuildPrompt(snap);
    const payload = {
      schema: 'urtext-studio-snapshot-v1',
      id: snap.id,
      createdAt: snap.createdAt,
      scoreTitle: snap.scoreTitle,
      presetId: snap.presetId,
      pageIdx: snap.pageIdx,
      totalPages: snap.totalPages,
      measureCount: snap.measureCount,
      zoom: snap.zoom,
      transpose: snap.transpose,
      theme: snap.theme,
      note: snap.note || '',
      annotations: Array.isArray(snap.annotations) ? snap.annotations : [],
      diagnostics: Array.isArray(snap.diagnostics) ? snap.diagnostics : [],
      dsl: snap.dsl || '',
    };
    const safeTitle = snapEscHtml(snap.scoreTitle || snap.id || 'Urtext Snapshot');
    const safePrompt = snapEscHtml(promptText);
    const safeJson = snapSafeJsonForScript(payload);
    return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>Urtext Snapshot — ${safeTitle}</title>
<style>
  body { font-family: system-ui, -apple-system, sans-serif; margin: 24px; background: #f8f7f4; color: #1c1917; line-height: 1.45; }
  h1 { font-size: 18px; margin: 0 0 6px; }
  .meta { font-size: 12px; color: #57534e; margin-bottom: 16px; }
  .card { background: #fff; border: 1px solid #d6d3d1; border-radius: 8px; padding: 14px; margin-bottom: 16px; }
  .shot { max-width: 100%; height: auto; border: 1px solid #e7e5e4; border-radius: 4px; display: block; background: #fff; }
  pre { background: #f5f5f4; padding: 12px; border-radius: 6px; overflow: auto; font-size: 12px; max-height: 360px; white-space: pre-wrap; }
  button { background: #1c1917; color: #fff; border: none; border-radius: 5px; padding: 6px 12px; font-size: 12px; cursor: pointer; }
</style>
</head>
<body>
  <h1>${safeTitle}</h1>
  <div class="meta">Captured ${snapEscHtml(snap.createdAt || '')} &middot; Page ${(snap.pageIdx || 0) + 1}/${snap.totalPages || 1} &middot; Annotations: ${payload.annotations.length}</div>
  <div class="card">
    <img class="shot" src="${snapEscHtml(imgSrc)}" alt="Marked-up Urtext Studio snapshot" />
  </div>
  <div class="card">
    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
      <strong>LLM Review Prompt</strong>
      <button type="button" id="copy-btn">Copy Prompt</button>
    </div>
    <pre id="prompt-box">${safePrompt}</pre>
  </div>
  <details class="card">
    <summary style="cursor:pointer;font-weight:600;font-size:13px;">Embedded Markup JSON</summary>
    <pre>${snapEscHtml(safeJson)}</pre>
  </details>
  <script type="application/json" id="urtext-snapshot-data">${safeJson}</script>
  <script>
    (function () {
      var btn = document.getElementById('copy-btn');
      var box = document.getElementById('prompt-box');
      if (btn && box) {
        btn.addEventListener('click', function () {
          var txt = box.textContent || '';
          if (navigator.clipboard && navigator.clipboard.writeText) {
            navigator.clipboard.writeText(txt).then(function () { btn.textContent = 'Copied!'; });
          }
        });
      }
    })();
  </script>
</body>
</html>`;
  }

  function snapTriggerDownload(filename, content, mimeType) {
    const blob = new Blob([content], { type: mimeType });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function snapDrawAnnotationsOnCtx(ctx, w, h, anns) {
    if (!Array.isArray(anns)) return;
    anns.forEach((a, idx) => {
      const color = a.color || '#e11d48';
      ctx.save();
      ctx.strokeStyle = color;
      ctx.fillStyle = color;
      ctx.lineWidth = Math.max(2, Math.round(w / 320));
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      if (a.type === 'pen' && Array.isArray(a.points) && a.points.length > 1) {
        ctx.beginPath();
        ctx.moveTo(a.points[0].x * w, a.points[0].y * h);
        for (let i = 1; i < a.points.length; i++) {
          ctx.lineTo(a.points[i].x * w, a.points[i].y * h);
        }
        ctx.stroke();
      } else if (a.type === 'rect') {
        const rx = a.x * w;
        const ry = a.y * h;
        const rw = a.w * w;
        const rh = a.h * h;
        ctx.fillStyle = color + '22';
        ctx.fillRect(rx, ry, rw, rh);
        ctx.strokeRect(rx, ry, rw, rh);
      } else if (a.type === 'pin') {
        const px = a.x * w;
        const py = a.y * h;
        const r = Math.max(11, Math.round(w / 68));
        ctx.beginPath();
        ctx.arc(px, py, r, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 2;
        ctx.stroke();
        ctx.fillStyle = '#ffffff';
        ctx.font = `bold ${Math.max(11, Math.round(r * 1.1))}px system-ui, sans-serif`;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(String(idx + 1), px, py + 0.5);
      }
      ctx.restore();
    });
  }

  function snapToast(msg) {
    if (typeof showToast === 'function') showToast(msg);
  }

  // Expose pure helpers for testing and programmatic access
  const UrtextSnapshotsAPI = {
    STORAGE_KEY: SNAP_STORAGE_KEY,
    list: snapLoadAll,
    buildPrompt: snapBuildPrompt,
    buildMarkedUpHtml: snapBuildMarkedUpHtml,
    deleteById(id) {
      const next = snapLoadAll().filter((s) => s.id !== id);
      return snapSaveAll(next);
    },
    clearAll() {
      return snapSaveAll([]);
    },
  };
  if (typeof window !== 'undefined') window.UrtextSnapshots = UrtextSnapshotsAPI;

  if (typeof document !== 'undefined' && document.getElementById('tab-snapshots')) {
    let activeSnapId = null;
    let draftAnns = [];
    let activeTool = 'pen';
    let activeColor = '#e11d48';
    let isDrawing = false;
    let curStroke = null;
    let rectStart = null;
    let baseImg = null;

    const elGallery = document.getElementById('snap-gallery');
    const elCountPill = document.getElementById('snap-count-pill');
    const elModal = document.getElementById('snapshot-modal');
    const elCanvas = document.getElementById('snap-markup-canvas');
    const elNote = document.getElementById('snap-note-input');
    const elAnnList = document.getElementById('snap-annotations-list');
    const elModalTitle = document.getElementById('snap-modal-title');
    const elStatus = document.getElementById('snap-status-line');

    function updateCountPill(items) {
      if (elCountPill) elCountPill.textContent = `${items.length} saved`;
    }

    function collectDiagnostics() {
      const out = [];
      try {
        const pre = document.getElementById('audit-json-output');
        if (pre && pre.textContent && pre.textContent.trim().startsWith('{')) {
          const parsed = JSON.parse(pre.textContent);
          if (Array.isArray(parsed.issues)) return parsed.issues.slice(0, 20);
          if (Array.isArray(parsed.warnings)) return parsed.warnings.slice(0, 20);
        }
      } catch (_) {}
      return out;
    }

    function renderGallery() {
      const items = snapLoadAll();
      updateCountPill(items);
      if (!elGallery) return;
      if (items.length === 0) {
        elGallery.innerHTML = '<div class="snap-empty">No local snapshots yet. Click <strong>Capture Page</strong> (or the toolbar camera button) to save to browser storage.</div>';
        return;
      }
      elGallery.innerHTML = items.map((s) => {
        const annCount = Array.isArray(s.annotations) ? s.annotations.length : 0;
        const label = snapEscHtml(s.scoreTitle || s.presetId || 'Snapshot');
        const ts = snapEscHtml((s.createdAt || '').replace('T', ' ').slice(0, 16));
        return `<div class="snap-card" data-snap-id="${snapEscHtml(s.id)}">
          <img class="snap-thumb" src="${snapEscHtml(s.imageDataUrl || '')}" alt="${label}" data-action="open" />
          <div class="snap-card-meta">
            <div class="snap-card-title">${label}</div>
            <div class="snap-card-sub">p.${(s.pageIdx || 0) + 1}/${s.totalPages || 1} · ${annCount} mark${annCount === 1 ? '' : 's'} · ${ts}</div>
            <div class="snap-card-actions">
              <button type="button" class="qs-btn" data-action="open">Markup</button>
              <button type="button" class="qs-btn" data-action="html">HTML</button>
              <button type="button" class="qs-btn" data-action="del">Del</button>
            </div>
          </div>
        </div>`;
      }).join('');
    }

    function redrawMarkupCanvas(preview) {
      if (!elCanvas || !baseImg) return;
      const ctx = elCanvas.getContext('2d');
      ctx.clearRect(0, 0, elCanvas.width, elCanvas.height);
      ctx.fillStyle = '#ffffff';
      ctx.fillRect(0, 0, elCanvas.width, elCanvas.height);
      ctx.drawImage(baseImg, 0, 0, elCanvas.width, elCanvas.height);
      snapDrawAnnotationsOnCtx(ctx, elCanvas.width, elCanvas.height, draftAnns);
      if (preview) snapDrawAnnotationsOnCtx(ctx, elCanvas.width, elCanvas.height, [preview]);
    }

    function renderAnnList() {
      if (!elAnnList) return;
      if (draftAnns.length === 0) {
        elAnnList.innerHTML = '<div class="snap-empty" style="padding:6px;">No marks yet. Select Pen, Box, or Pin and draw on the snapshot.</div>';
        return;
      }
      elAnnList.innerHTML = draftAnns.map((a, idx) => {
        const lbl = snapEscHtml(a.label || (a.type === 'rect' ? 'Highlighted box' : a.type === 'pen' ? 'Freehand mark' : 'Pin'));
        return `<div class="snap-ann-row"><span><strong>#${idx + 1}</strong> [${snapEscHtml(a.type)}] ${lbl}</span><button type="button" class="qs-btn" data-del-ann="${idx}" style="padding:1px 5px;font-size:10px;">×</button></div>`;
      }).join('');
    }

    function getActiveSnapshot() {
      return snapLoadAll().find((s) => s.id === activeSnapId) || null;
    }

    function commitDraftToStorage() {
      const items = snapLoadAll();
      const idx = items.findIndex((s) => s.id === activeSnapId);
      if (idx < 0) return { ok: false, error: 'Snapshot not found' };
      items[idx].annotations = draftAnns.slice();
      items[idx].note = elNote ? elNote.value : '';
      const res = snapSaveAll(items);
      if (res.ok) renderGallery();
      return res;
    }

    function renderCompositeDataUrl(snap) {
      if (!snap) return '';
      if (elCanvas && baseImg && snap.id === activeSnapId) {
        redrawMarkupCanvas(null);
        return elCanvas.toDataURL('image/png');
      }
      return snap.imageDataUrl || '';
    }

    function openModal(id) {
      const snap = snapLoadAll().find((s) => s.id === id);
      if (!snap || !elModal || !elCanvas) return;
      activeSnapId = snap.id;
      draftAnns = Array.isArray(snap.annotations) ? snap.annotations.map((a) => Object.assign({}, a)) : [];
      if (elNote) elNote.value = snap.note || '';
      if (elModalTitle) elModalTitle.textContent = `${snap.scoreTitle || 'Snapshot'} — Page ${(snap.pageIdx || 0) + 1}/${snap.totalPages || 1}`;
      if (elStatus) elStatus.textContent = 'Stored locally in browser localStorage (no server required).';
      renderAnnList();
      elModal.classList.add('open');

      const img = new Image();
      img.onload = () => {
        baseImg = img;
        elCanvas.width = img.naturalWidth || 960;
        elCanvas.height = img.naturalHeight || 1240;
        redrawMarkupCanvas(null);
      };
      img.src = snap.imageDataUrl || '';
    }

    function closeModal() {
      if (elModal) elModal.classList.remove('open');
      activeSnapId = null;
      baseImg = null;
    }

    async function captureCurrentPage() {
      const sheets = Array.from(document.querySelectorAll('#pages-container .paper-sheet'));
      const pageIdx = (typeof state !== 'undefined' && Number.isInteger(state.currentPage)) ? state.currentPage : 0;
      const sheet = document.querySelector(`#pages-container .paper-sheet[data-page="${pageIdx}"]`) || sheets[0];
      const svg = sheet ? sheet.querySelector('svg') : document.querySelector('#pages-container svg');
      if (!svg) {
        snapToast('No engraved score SVG found to capture.');
        return;
      }
      const vb = svg.viewBox && svg.viewBox.baseVal;
      const w = (vb && vb.width > 0) ? vb.width : (svg.clientWidth || 816);
      const h = (vb && vb.height > 0) ? vb.height : (svg.clientHeight || 1056);
      const scale = Math.min(1.5, 1100 / Math.max(w, 1));
      const cw = Math.max(200, Math.round(w * scale));
      const ch = Math.max(200, Math.round(h * scale));

      const serializer = new XMLSerializer();
      let svgText = serializer.serializeToString(svg);
      if (!/xmlns=/.test(svgText)) {
        svgText = svgText.replace('<svg', '<svg xmlns="http://www.w3.org/2000/svg"');
      }
      const blob = new Blob([svgText], { type: 'image/svg+xml;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      try {
        const img = await new Promise((resolve, reject) => {
          const i = new Image();
          i.onload = () => resolve(i);
          i.onerror = reject;
          i.src = url;
        });
        const canvas = document.createElement('canvas');
        canvas.width = cw;
        canvas.height = ch;
        const ctx = canvas.getContext('2d');
        ctx.fillStyle = '#ffffff';
        ctx.fillRect(0, 0, cw, ch);
        ctx.drawImage(img, 0, 0, cw, ch);

        let dataUrl = canvas.toDataURL('image/png');
        if (dataUrl.length > 900_000) {
          dataUrl = canvas.toDataURL('image/jpeg', 0.85);
        }
        const scoreTitle = (typeof state !== 'undefined' && state.score && state.score.meta && state.score.meta.title)
          ? state.score.meta.title
          : ((typeof state !== 'undefined' && state.presetId) || 'Urtext Score');
        const snap = {
          id: snapNextId(),
          createdAt: new Date().toISOString(),
          scoreTitle,
          presetId: (typeof state !== 'undefined' && state.presetId) || '',
          pageIdx,
          totalPages: Math.max(1, sheets.length),
          measureCount: (typeof state !== 'undefined' && state.score && state.score.measureCount) || 0,
          zoom: (typeof state !== 'undefined' && state.zoom) || 1,
          transpose: (typeof state !== 'undefined' && state.transpose) || 0,
          theme: (typeof state !== 'undefined' && state.theme) || 'cream',
          dsl: (typeof state !== 'undefined' && state.dsl) || '',
          note: '',
          diagnostics: collectDiagnostics(),
          annotations: [],
          imageDataUrl: dataUrl,
        };
        const items = snapLoadAll();
        items.unshift(snap);
        while (items.length > SNAP_MAX_ITEMS) items.pop();
        let saveRes = snapSaveAll(items);
        if (!saveRes.ok && dataUrl.startsWith('data:image/png')) {
          snap.imageDataUrl = canvas.toDataURL('image/jpeg', 0.72);
          saveRes = snapSaveAll(items);
        }
        if (!saveRes.ok) {
          snapToast(saveRes.error || 'Could not save snapshot.');
          return;
        }
        renderGallery();
        snapToast(`Saved snapshot (${items.length} in local storage)`);
        openModal(snap.id);
      } catch (err) {
        snapToast(`Snapshot capture failed: ${err && err.message ? err.message : err}`);
      } finally {
        URL.revokeObjectURL(url);
      }
    }

    function canvasCoords(ev) {
      const rect = elCanvas.getBoundingClientRect();
      return {
        x: Math.max(0, Math.min(1, (ev.clientX - rect.left) / Math.max(1, rect.width))),
        y: Math.max(0, Math.min(1, (ev.clientY - rect.top) / Math.max(1, rect.height))),
      };
    }

    if (elCanvas) {
      elCanvas.addEventListener('pointerdown', (ev) => {
        if (!baseImg) return;
        const pt = canvasCoords(ev);
        if (activeTool === 'pin') {
          const label = window.prompt('Pin note (short description of issue):', '') || '';
          draftAnns.push({ type: 'pin', x: pt.x, y: pt.y, color: activeColor, label: label.trim() });
          renderAnnList();
          redrawMarkupCanvas(null);
          commitDraftToStorage();
          return;
        }
        isDrawing = true;
        if (activeTool === 'pen') {
          curStroke = { type: 'pen', color: activeColor, points: [pt], label: '' };
        } else if (activeTool === 'rect') {
          rectStart = pt;
        }
      });

      elCanvas.addEventListener('pointermove', (ev) => {
        if (!isDrawing || !baseImg) return;
        const pt = canvasCoords(ev);
        if (activeTool === 'pen' && curStroke) {
          curStroke.points.push(pt);
          redrawMarkupCanvas(curStroke);
        } else if (activeTool === 'rect' && rectStart) {
          const x = Math.min(rectStart.x, pt.x);
          const y = Math.min(rectStart.y, pt.y);
          const w = Math.abs(pt.x - rectStart.x);
          const h = Math.abs(pt.y - rectStart.y);
          redrawMarkupCanvas({ type: 'rect', x, y, w, h, color: activeColor });
        }
      });

      window.addEventListener('pointerup', (ev) => {
        if (!isDrawing) return;
        isDrawing = false;
        if (activeTool === 'pen' && curStroke && curStroke.points.length > 1) {
          draftAnns.push(curStroke);
          renderAnnList();
          redrawMarkupCanvas(null);
          commitDraftToStorage();
        } else if (activeTool === 'rect' && rectStart) {
          const pt = canvasCoords(ev);
          const x = Math.min(rectStart.x, pt.x);
          const y = Math.min(rectStart.y, pt.y);
          const w = Math.abs(pt.x - rectStart.x);
          const h = Math.abs(pt.y - rectStart.y);
          if (w > 0.01 && h > 0.01) {
            draftAnns.push({ type: 'rect', x, y, w, h, color: activeColor, label: '' });
            renderAnnList();
            redrawMarkupCanvas(null);
            commitDraftToStorage();
          }
        }
        curStroke = null;
        rectStart = null;
      });
    }

    const bind = (id, fn) => {
      const el = document.getElementById(id);
      if (el) el.addEventListener('click', fn);
    };

    bind('btn-snapshot', captureCurrentPage);
    bind('btn-snap-capture', captureCurrentPage);
    bind('btn-snap-clear-all', () => {
      if (snapLoadAll().length === 0) return;
      if (!window.confirm('Delete all locally saved snapshots?')) return;
      snapSaveAll([]);
      renderGallery();
      snapToast('Cleared all snapshots.');
    });
    bind('btn-snap-modal-close', closeModal);
    bind('btn-snap-undo', () => {
      if (draftAnns.length === 0) return;
      draftAnns.pop();
      renderAnnList();
      redrawMarkupCanvas(null);
      commitDraftToStorage();
    });
    bind('btn-snap-clear-marks', () => {
      draftAnns = [];
      renderAnnList();
      redrawMarkupCanvas(null);
      commitDraftToStorage();
    });
    bind('btn-snap-save', () => {
      const res = commitDraftToStorage();
      if (elStatus) elStatus.textContent = res.ok ? 'Saved markup to localStorage.' : res.error;
      snapToast(res.ok ? 'Markup saved locally.' : res.error);
    });
    bind('btn-snap-copy-prompt', () => {
      const snap = getActiveSnapshot();
      if (!snap) return;
      snap.annotations = draftAnns.slice();
      snap.note = elNote ? elNote.value : '';
      const txt = snapBuildPrompt(snap);
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(txt).then(() => snapToast('LLM prompt copied to clipboard.'));
      } else {
        snapToast('Clipboard unavailable — use Download prompt.md.');
      }
    });
    bind('btn-snap-dl-prompt', () => {
      const snap = getActiveSnapshot();
      if (!snap) return;
      snap.annotations = draftAnns.slice();
      snap.note = elNote ? elNote.value : '';
      snapTriggerDownload(`urtext-${snap.id}-prompt.md`, snapBuildPrompt(snap), 'text/markdown;charset=utf-8');
    });
    bind('btn-snap-dl-html', () => {
      const snap = getActiveSnapshot();
      if (!snap) return;
      snap.annotations = draftAnns.slice();
      snap.note = elNote ? elNote.value : '';
      commitDraftToStorage();
      const comp = renderCompositeDataUrl(snap);
      snapTriggerDownload(`urtext-${snap.id}.html`, snapBuildMarkedUpHtml(snap, comp), 'text/html;charset=utf-8');
    });

    document.querySelectorAll('[data-snap-tool]').forEach((btn) => {
      btn.addEventListener('click', () => {
        document.querySelectorAll('[data-snap-tool]').forEach((b) => b.classList.remove('active'));
        btn.classList.add('active');
        activeTool = btn.dataset.snapTool;
      });
    });

    document.querySelectorAll('[data-snap-color]').forEach((btn) => {
      btn.addEventListener('click', () => {
        document.querySelectorAll('[data-snap-color]').forEach((b) => b.classList.remove('active'));
        btn.classList.add('active');
        activeColor = btn.dataset.snapColor;
      });
    });

    if (elAnnList) {
      elAnnList.addEventListener('click', (ev) => {
        const delIdx = ev.target && ev.target.dataset ? ev.target.dataset.delAnn : undefined;
        if (delIdx !== undefined) {
          draftAnns.splice(Number(delIdx), 1);
          renderAnnList();
          redrawMarkupCanvas(null);
          commitDraftToStorage();
        }
      });
    }

    if (elGallery) {
      elGallery.addEventListener('click', (ev) => {
        const card = ev.target.closest('.snap-card');
        if (!card) return;
        const id = card.dataset.snapId;
        const action = ev.target.dataset && ev.target.dataset.action;
        if (action === 'open') openModal(id);
        else if (action === 'del') {
          UrtextSnapshotsAPI.deleteById(id);
          renderGallery();
        } else if (action === 'html') {
          const snap = snapLoadAll().find((s) => s.id === id);
          if (snap) snapTriggerDownload(`urtext-${snap.id}.html`, snapBuildMarkedUpHtml(snap, snap.imageDataUrl), 'text/html;charset=utf-8');
        }
      });
    }

    renderGallery();
  }
