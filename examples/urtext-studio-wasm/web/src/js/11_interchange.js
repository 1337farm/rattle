  // === Wave 38 & 42: Interchange (PDF/SVG/MusicXML/MEI/MIDI), Part Extraction & WYSIWYG Canvas Editing ===
  const undoStack = new window.UrtextIO.UndoRedoStack(50);
  state.activePart = 'all';
  state.fullDsl = state.dsl || '';
  state.selectedNote = null;

  function syncPartDropdown(dslText) {
    const sel = $('part-select');
    if (!sel || !window.UrtextIO) return;
    const parts = window.UrtextIO.listDslParts(dslText);
    const prev = state.activePart || 'all';
    sel.replaceChildren();
    const allOpt = document.createElement('option');
    allOpt.value = 'all';
    allOpt.textContent = 'Full Score';
    const frag = document.createDocumentFragment();
    frag.appendChild(allOpt);
    for (const pt of parts) {
      const opt = document.createElement('option');
      opt.value = pt;
      opt.textContent = pt;
      frag.appendChild(opt);
    }
    sel.appendChild(frag);
    sel.value = (prev !== 'all' && parts.includes(prev)) ? prev : 'all';
    state.activePart = sel.value;
  }

  function triggerBlobDownload(data, filename, mime) {
    if (typeof URL === 'undefined' || typeof URL.createObjectURL !== 'function') return false;
    const blob = data instanceof Blob ? data : new Blob([data], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function applyDslWithUndo(nextDsl, toastMsg) {
    undoStack.push($('dsl-editor').value);
    $('dsl-editor').value = nextDsl;
    state.dsl = nextDsl;
    if (state.activePart === 'all') state.fullDsl = nextDsl;
    reEngrave();
    if (toastMsg) showToast(toastMsg);
  }

  if ($('part-select')) {
    $('part-select').addEventListener('change', () => {
      const part = $('part-select').value;
      const prevPart = state.activePart || 'all';
      const voiceToStaff = (p) => {
        const m = /^V(\d+)/i.exec(String(p || '').trim());
        return m ? Math.max(0, parseInt(m[1], 10) - 1) : -1;
      };
      if (prevPart === 'all') {
        state.fullDsl = $('dsl-editor').value;
        state.fullClefOverrides = { ...(state.clefOverrides || {}) };
        state.fullPartOverrides = { ...(state.partOverrides || {}) };
      } else {
        const prevStaff = voiceToStaff(prevPart);
        if (prevStaff >= 0) {
          if (!state.fullClefOverrides) state.fullClefOverrides = {};
          if (state.clefOverrides && state.clefOverrides[0]) state.fullClefOverrides[prevStaff] = state.clefOverrides[0];
          else delete state.fullClefOverrides[prevStaff];
          if (!state.fullPartOverrides) state.fullPartOverrides = {};
          if (state.partOverrides && state.partOverrides[0]) state.fullPartOverrides[prevStaff] = state.partOverrides[0];
          else delete state.fullPartOverrides[prevStaff];
        }
      }
      state.activePart = part;
      state.selectedNote = null;
      if (part === 'all') {
        state.clefOverrides = { ...(state.fullClefOverrides || {}) };
        state.partOverrides = { ...(state.fullPartOverrides || {}) };
      } else {
        const sIdx = voiceToStaff(part);
        const ov = sIdx >= 0 && state.fullClefOverrides ? state.fullClefOverrides[sIdx] : null;
        state.clefOverrides = ov ? { 0: ov } : {};
        const pov = sIdx >= 0 && state.fullPartOverrides ? state.fullPartOverrides[sIdx] : null;
        state.partOverrides = pov ? { 0: pov } : {};
      }
      const filtered = window.UrtextIO.filterDslByPart(state.fullDsl || $('dsl-editor').value, part);
      $('dsl-editor').value = filtered;
      state.dsl = filtered;
      if (typeof window.__urtextSyncPartSynthOverrides === 'function') window.__urtextSyncPartSynthOverrides();
      reEngrave();
      showToast(part === 'all' ? 'Showing full score' : `Extracted part ${part}`);
    });
  }

  function resolvePdfLandscape(activePart, choice) {
    if (choice === 'landscape') return true;
    if (choice === 'portrait') return false;
    if (activePart && activePart !== 'all') return false; // Single-part export -> Portrait
    const sc = state.score;
    if (!sc) return false;
    const isMultiPart = Boolean(sc.v2 && (
      (Array.isArray(sc.meta.parts) && sc.meta.parts.length >= 2) ||
      (Array.isArray(sc.meta.instruments) && sc.meta.instruments.length >= 2) ||
      (Array.isArray(sc.meta.clefs) && sc.meta.clefs.length >= 2)
    ));
    const isOrchScore = Boolean(sc.v3 || sc.v4 || isMultiPart);
    const numParts = Math.max(
      sc.v4 ? 4 : sc.v3 ? 3 : isOrchScore ? 2 : 1,
      Array.isArray(sc.meta.parts) ? sc.meta.parts.length : 0
    );
    return isOrchScore && numParts >= 2 && numParts <= 4; // Chamber full score -> Landscape; 5+ parts -> Portrait
  }

  if ($('btn-export-pdf')) {
    $('btn-export-pdf').addEventListener('click', async () => {
      const dsl = $('dsl-editor').value;
      const choice = ($('pdf-orient-select') && $('pdf-orient-select').value) || 'auto';
      const useLandscape = resolvePdfLandscape(state.activePart, choice);
      let dynStyle = document.getElementById('urtext-print-orient-style');
      if (!dynStyle) {
        dynStyle = document.createElement('style');
        dynStyle.id = 'urtext-print-orient-style';
        document.head.appendChild(dynStyle);
      }
      dynStyle.textContent = useLandscape
        ? '@page { size: letter landscape; margin: 0.35in; } @media print { #pages-container .paper-sheet, #pages-container svg { max-width: 10.2in !important; max-height: 7.5in !important; } }'
        : '@page { size: letter portrait; margin: 0.22in; } @media print { #pages-container .paper-sheet, #pages-container svg { max-width: 7.8in !important; max-height: 10.2in !important; } }';
      if (location.protocol.startsWith('http')) {
        try {
          const resp = await fetch('/api/render-pdf', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ dsl, paper: 'letter', landscape: useLandscape, fitOnePage: true, clefOverrides: state.clefOverrides, partOverrides: state.partOverrides })
          });
          if (resp.ok) {
            const pdfBlob = await resp.blob();
            triggerBlobDownload(pdfBlob, 'urtext_score.pdf', 'application/pdf');
            showToast('Downloaded vector PDF from server');
            return;
          }
        } catch (_err) { /* fallback to print */ }
      }
      window.print();
    });
  }

  if ($('btn-export-go')) {
    $('btn-export-go').addEventListener('click', () => {
      try {
        const fmt = $('export-format') ? $('export-format').value : 'svg';
        const dsl = $('dsl-editor').value;
        const score = parseScoreDSL(dsl, state.transpose || 0);
        if (state.clefOverrides && score.meta) {
          const clefs = Array.isArray(score.meta.clefs) ? [...score.meta.clefs] : [score.meta.clef || 'treble'];
          for (const [k, v] of Object.entries(state.clefOverrides)) {
            const idx = parseInt(k, 10);
            if (Number.isFinite(idx) && idx >= 0 && v) clefs[idx] = v;
          }
          score.meta.clefs = clefs;
          if (clefs[0]) score.meta.clef = clefs[0];
        }
        if (state.partOverrides && score.meta) {
          const parts = Array.isArray(score.meta.parts) ? [...score.meta.parts] : [];
          for (const [k, v] of Object.entries(state.partOverrides)) {
            const idx = parseInt(k, 10);
            if (Number.isFinite(idx) && idx >= 0 && v) parts[idx] = v;
          }
          if (parts.length) score.meta.parts = parts;
        }
        const baseName = (score.meta.title || 'urtext_score').toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '') || 'urtext_score';
        if (fmt === 'svg') {
          const svgStr = window.UrtextIO.exportSVG($('pages-container'), score.meta.title);
          if (!svgStr) throw new Error('No rendered SVG available to export');
          triggerBlobDownload(svgStr, `${baseName}.svg`, 'image/svg+xml;charset=utf-8');
          showToast(`Exported ${baseName}.svg`);
        } else if (fmt === 'musicxml') {
          const xmlStr = window.UrtextIO.exportMusicXML(score);
          triggerBlobDownload(xmlStr, `${baseName}.musicxml`, 'application/vnd.recordare.musicxml+xml;charset=utf-8');
          showToast(`Exported ${baseName}.musicxml`);
        } else if (fmt === 'mei') {
          const meiStr = window.UrtextIO.exportMEI(score);
          triggerBlobDownload(meiStr, `${baseName}.mei`, 'application/mei+xml;charset=utf-8');
          showToast(`Exported ${baseName}.mei`);
        } else if (fmt === 'midi') {
          const midiBytes = window.UrtextIO.exportMIDI(score, state.bpm, (evs) => urtextWasm.ready ? urtextWasm.realizePerformance(evs) : null);
          triggerBlobDownload(midiBytes, `${baseName}.mid`, 'audio/midi');
          showToast(`Exported ${baseName}.mid`);
        }
      } catch (err) {
        showToast(`Export failed: ${err && err.message ? err.message : err}`);
      }
    });
  }

  async function handleImportedFile(file) {
    if (!file) return;
    const name = file.name.toLowerCase();
    if (/\.(png|jpe?g|webp|pdf)$/.test(name)) {
      if (typeof window.__urtextOmrImport === 'function') {
        await window.__urtextOmrImport(file);
      } else {
        showToast('OMR importer not initialized yet.');
      }
      return;
    }
    try {
      let importedDsl = '';
      if (name.endsWith('.mid') || name.endsWith('.midi')) {
        importedDsl = window.UrtextIO.importMIDI(await file.arrayBuffer());
      } else {
        const text = (await file.text()).replace(/^\uFEFF/, '');
        const isMeiXml = /^\s*(?:<\?xml[\s\S]{0,240}\?>\s*)?(?:<![\s\S]{0,240}>\s*)*<mei\b/i.test(text);
        const isMusicXml = /^\s*(?:<\?xml[\s\S]{0,240}\?>\s*)?(?:<![\s\S]{0,240}>\s*)*<score-(?:partwise|timewise)\b/i.test(text);
        const isLilyPond = /^\s*(?:%[^\n]*\n\s*)*(?:\\version\b|\\score\b|\\header\b|\\relative\b)/.test(text);
        if (name.endsWith('.mei') || isMeiXml) {
          importedDsl = window.UrtextIO.importMEI(text);
        } else if (name.endsWith('.musicxml') || name.endsWith('.xml') || isMusicXml) {
          importedDsl = window.UrtextIO.importMusicXML(text);
        } else if (name.endsWith('.ly') || name.endsWith('.ily') || isLilyPond) {
          importedDsl = window.UrtextIO.importLilyPond(text);
        } else {
          importedDsl = text;
        }
      }
      if (!importedDsl || !importedDsl.trim()) {
        throw new Error('No playable notation found in file');
      }
      state.activePart = 'all';
      state.fullDsl = importedDsl;
      state.selectedNote = null;
      applyDslWithUndo(importedDsl, `Imported ${file.name}`);
      syncPartDropdown(importedDsl);
    } catch (err) {
      showToast(`Import failed: ${err.message || err}`);
    }
  }

  if ($('btn-import-file') && $('file-import-input')) {
    $('btn-import-file').addEventListener('click', () => $('file-import-input').click());
    $('file-import-input').addEventListener('change', (e) => {
      const f = e.target.files && e.target.files[0];
      if (f) handleImportedFile(f);
      e.target.value = '';
    });
  }

  if ($('score-viewport')) {
    $('score-viewport').addEventListener('dragover', (e) => { e.preventDefault(); });
    $('score-viewport').addEventListener('drop', (e) => {
      e.preventDefault();
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f) handleImportedFile(f);
    });
    // Wave 42: Direct SVG click-to-select note for WYSIWYG keyboard editing
    $('score-viewport').addEventListener('click', (e) => {
      const hit = e.target && e.target.closest ? e.target.closest('.note-group') : null;
      if (!hit) return;
      const vId = hit.getAttribute('data-voice') || 'V1';
      const rawIdx = hit.getAttribute('data-voice-note-idx');
      const vNoteIdx = rawIdx !== null && rawIdx !== '' ? parseInt(rawIdx, 10) : -1;
      const allHits = Array.from($('score-viewport').querySelectorAll('.note-group'));
      if (vNoteIdx >= 0) {
        allHits.forEach(el => el.classList.remove('selected-edit'));
        allHits.forEach(el => {
          if (el.getAttribute('data-voice') === vId && el.getAttribute('data-voice-note-idx') === String(vNoteIdx)) {
            el.classList.add('selected-edit');
          }
        });
        state.selectedNote = { voiceId: vId, noteIdx: vNoteIdx };
      }
    }, true);
  }

  function syncPartVoiceToFullDsl(fullDsl, voiceId, partDsl) {
    if (!fullDsl || !voiceId || voiceId === 'all' || !partDsl) return fullDsl;
    const extractBlock = (src, vid) => {
      const re = new RegExp('(^|\\n)(' + vid + ':[\\s\\S]*?)(?=\\nV\\d+[a-z]?:|$)');
      const m = re.exec(src);
      return m ? m[2] : null;
    };
    const newBlock = extractBlock(partDsl, voiceId) || extractBlock(partDsl, 'V1');
    if (!newBlock) return fullDsl;
    const normalizedBlock = newBlock.replace(/^V\d+[a-z]?:/, `${voiceId}:`);
    const reFull = new RegExp('(^|\\n)(' + voiceId + ':[\\s\\S]*?)(?=\\nV\\d+[a-z]?:|$)');
    return reFull.test(fullDsl) ? fullDsl.replace(reFull, `$1${normalizedBlock}`) : fullDsl;
  }

  function performUndo() {
    const prev = undoStack.undo($('dsl-editor').value);
    if (prev == null) return false;
    $('dsl-editor').value = prev;
    state.dsl = prev;
    if (state.activePart === 'all') state.fullDsl = prev;
    else if (state.fullDsl) state.fullDsl = syncPartVoiceToFullDsl(state.fullDsl, state.activePart, prev);
    reEngrave();
    state.selectedNote = null;
    showToast('Undid last edit');
    return true;
  }

  function performRedo() {
    const next = undoStack.redo($('dsl-editor').value);
    if (next == null) return false;
    $('dsl-editor').value = next;
    state.dsl = next;
    if (state.activePart === 'all') state.fullDsl = next;
    else if (state.fullDsl) state.fullDsl = syncPartVoiceToFullDsl(state.fullDsl, state.activePart, next);
    reEngrave();
    state.selectedNote = null;
    showToast('Redid edit');
    return true;
  }

  if ($('btn-undo')) $('btn-undo').addEventListener('click', performUndo);
  if ($('btn-redo')) $('btn-redo').addEventListener('click', performRedo);

  function applyWysiwygEdit(action) {
    if (!state.selectedNote) return false;
    const res = window.UrtextIO.editNoteTokenInDsl($('dsl-editor').value, state.selectedNote.voiceId, state.selectedNote.noteIdx, action);
    if (!res.modified) return false;
    if (state.activePart && state.activePart !== 'all' && state.fullDsl) {
      const targetVoice = (state.selectedNote.voiceId && state.selectedNote.voiceId !== 'V1') ? state.selectedNote.voiceId : state.activePart;
      const fullRes = window.UrtextIO.editNoteTokenInDsl(state.fullDsl, targetVoice, state.selectedNote.noteIdx, action);
      if (fullRes.modified) state.fullDsl = fullRes.dsl;
    }
    applyDslWithUndo(res.dsl, 'Edited note');
    const hits = $('score-viewport').querySelectorAll('.note-group');
    const selVoice = state.selectedNote.voiceId;
    const selIdx = String(state.selectedNote.noteIdx);
    hits.forEach(el => {
      if (el.getAttribute('data-voice') === selVoice && el.getAttribute('data-voice-note-idx') === selIdx) {
        el.classList.add('selected-edit');
      }
    });
    return true;
  }

  window.addEventListener('keydown', (e) => {
    if (e.target && (e.target.tagName === 'TEXTAREA' || e.target.tagName === 'INPUT' || e.target.tagName === 'SELECT')) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) performRedo(); else performUndo();
      return;
    }
    if (!state.selectedNote || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === 'Escape') {
      document.querySelectorAll('.note-group.selected-edit').forEach(el => el.classList.remove('selected-edit'));
      state.selectedNote = null;
      return;
    }
    if (e.key === 'ArrowUp') { e.preventDefault(); applyWysiwygEdit({ pitchDelta: e.shiftKey ? 7 : 1 }); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); applyWysiwygEdit({ pitchDelta: e.shiftKey ? -7 : -1 }); }
    else if (e.key === '#') { e.preventDefault(); applyWysiwygEdit({ accidental: '#' }); }
    else if (e.key === 'b') { e.preventDefault(); applyWysiwygEdit({ accidental: 'b' }); }
    else if (e.key === 'n') { e.preventDefault(); applyWysiwygEdit({ accidental: '' }); }
    else if (e.key === 'r' || e.key === 'R') { e.preventDefault(); applyWysiwygEdit({ toggleRest: true }); }
    else if (['1', '2', '3', '4', '5', '6'].includes(e.key)) {
      const durMap = { '1': '1', '2': '2', '3': '4', '4': '8', '5': '16', '6': '32' };
      e.preventDefault();
      applyWysiwygEdit({ duration: durMap[e.key] });
    }
  });

  // Sync part dropdown when preset or DSL changes
  if ($('score-select')) {
    $('score-select').addEventListener('change', () => {
      state.activePart = 'all';
      state.selectedNote = null;
      if (window.UrtextSynth && typeof window.UrtextSynth.clearPartOverrides === 'function') {
        window.UrtextSynth.clearPartOverrides();
      }
      state.fullDsl = $('dsl-editor').value;
      syncPartDropdown(state.fullDsl);
    });
  }
  if ($('btn-dsl-apply')) {
    $('btn-dsl-apply').addEventListener('click', () => {
      if (state.activePart === 'all') {
        state.fullDsl = $('dsl-editor').value;
        syncPartDropdown(state.fullDsl);
      }
    });
  }

