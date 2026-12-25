  // === Wave 46: Hot-Swappable Physical-Modeling Synth Plugin Selector ===
  function syncSynthDropdown() {
    const sel = $('synth-plugin-select');
    if (!sel || !window.UrtextSynth) return;
    const active = window.UrtextSynth.getActive();
    const plugins = window.UrtextSynth.list();
    sel.replaceChildren();
    const autoOpt = document.createElement('option');
    autoOpt.value = 'auto';
    autoOpt.textContent = 'Auto (Per-Part)';
    const frag = document.createDocumentFragment();
    frag.appendChild(autoOpt);
    for (const pl of plugins) {
      const opt = document.createElement('option');
      opt.value = pl.id;
      opt.textContent = pl.name;
      frag.appendChild(opt);
    }
    sel.appendChild(frag);
    sel.value = active;
  }
  if (window.UrtextSynth) {
    syncSynthDropdown();
    window.UrtextSynth.onChange(() => syncSynthDropdown());
    if ($('synth-plugin-select')) {
      $('synth-plugin-select').addEventListener('change', () => {
        const id = $('synth-plugin-select').value;
        window.UrtextSynth.setActive(id);
        const label = id === 'auto' ? 'Auto (Score Instrument)' : (window.UrtextSynth.get(id)?.name || id);
        showToast(`Synth plugin: ${label}`);
      });
    }
  }

  // === Wave 48: Custom Themed Repertoire Dropdown (replaces native OS select dialog) ===
  const PRESET_SUBTITLES = {
    bach_prelude: 'Piano · Grand Staff · BWV 846',
    beethoven_moonlight: 'Piano · 3-Voice Grand Staff · Op. 27/2 (I. Complete, 69 mm.)',
    mozart_k545: 'Piano · Grand Staff · K. 545',
    petzold_minuet_g: 'Piano · Grand Staff · BWV Anh. 114',
    tarrega_lagrima: 'Classical Guitar · Standard + 6-String TAB',
    violin_bassoon_duo: 'Multi-Staff · Solo Violin & Bassoon',
    holly_and_ivy: 'Quartet · D major · 3/4 (Staff 4: Alto → Bass clef switch)',
  };
  function initCustomScoreDropdown() {
    const sel = $('score-select');
    const btn = $('score-dd-btn');
    const lbl = $('score-dd-label');
    const menu = $('score-dd-menu');
    if (!sel || !btn || !lbl || !menu) return;

    const syncLabel = () => {
      const opt = sel.options[sel.selectedIndex] || sel.options[0];
      if (opt) lbl.textContent = opt.textContent.replace(/\s*\(Multi-Staff\)\s*/i, '');
      menu.querySelectorAll('.urtext-dd-item').forEach((item) => {
        const isAct = item.dataset.value === sel.value;
        item.classList.toggle('active', isAct);
        item.setAttribute('aria-selected', isAct ? 'true' : 'false');
        const chk = item.querySelector('.dd-check');
        if (chk) chk.textContent = isAct ? '✓' : '';
      });
    };

    const renderItems = () => {
      menu.innerHTML = '';
      Array.from(sel.options).forEach((opt) => {
        const item = document.createElement('button');
        item.type = 'button';
        item.className = 'urtext-dd-item';
        item.setAttribute('role', 'option');
        item.dataset.value = opt.value;
        const textWrap = document.createElement('span');
        const t = document.createElement('span');
        t.className = 'dd-item-title';
        t.textContent = opt.textContent;
        const sub = document.createElement('span');
        sub.className = 'dd-item-sub';
        sub.textContent = PRESET_SUBTITLES[opt.value] || '';
        textWrap.appendChild(t);
        if (sub.textContent) textWrap.appendChild(sub);
        const chk = document.createElement('span');
        chk.className = 'dd-check';
        chk.setAttribute('aria-hidden', 'true');
        item.appendChild(textWrap);
        item.appendChild(chk);
        item.addEventListener('click', (e) => {
          e.stopPropagation();
          closeMenu();
          if (sel.value !== opt.value) {
            sel.value = opt.value;
            sel.dispatchEvent(new Event('change', { bubbles: true }));
          }
          syncLabel();
        });
        menu.appendChild(item);
      });
      syncLabel();
    };

    const positionMenu = () => {
      const r = btn.getBoundingClientRect();
      const vw = window.innerWidth || 390;
      const menuW = Math.min(340, vw - 16);
      const left = Math.max(8, Math.min(r.left, vw - menuW - 8));
      menu.style.left = `${left}px`;
      menu.style.top = `${r.bottom + 5}px`;
      menu.style.width = `${menuW}px`;
    };

    const closeMenu = () => {
      menu.classList.remove('open');
      btn.setAttribute('aria-expanded', 'false');
    };

    const openMenu = () => {
      renderItems();
      positionMenu();
      menu.classList.add('open');
      btn.setAttribute('aria-expanded', 'true');
      const act = menu.querySelector('.urtext-dd-item.active');
      if (act) act.scrollIntoView({ block: 'nearest' });
    };

    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      if (menu.classList.contains('open')) closeMenu();
      else openMenu();
    });
    btn.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        openMenu();
      } else if (e.key === 'Escape') {
        closeMenu();
      }
    });
    menu.addEventListener('keydown', (e) => {
      const items = Array.from(menu.querySelectorAll('.urtext-dd-item'));
      if (items.length === 0) return;
      const idx = items.indexOf(document.activeElement);
      if (e.key === 'Escape') { closeMenu(); btn.focus(); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); items[idx < 0 ? 0 : (idx + 1) % items.length].focus(); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); items[idx < 0 ? items.length - 1 : (idx - 1 + items.length) % items.length].focus(); }
    });
    document.addEventListener('click', (e) => {
      if (menu.classList.contains('open') && !menu.contains(e.target) && !btn.contains(e.target)) closeMenu();
    });
    window.addEventListener('resize', closeMenu);
    sel.addEventListener('change', syncLabel);

    renderItems();
  }
  initCustomScoreDropdown();

  window.__urtextAudit = { runEngraverAudit, ENGRAVER_LAB_SCENARIOS, engraver, parseScoreDSL, parseNotePitch, computeTransposition, KEY_SIGS, DUR_MAP, diatonicToStaffPos, PagePixelGuard, realizeVoiceWithRattleWasm, midiToFreq, solveGuitarFretting, urtextWasm, UrtextIO: window.UrtextIO, UrtextSynth: window.UrtextSynth, undoStack, applyWysiwygEdit, performUndo, performRedo, syncPartDropdown };

  // Boot (pure demand-driven logic — zero rAF)
  buildMiniKeyboard();
  initWebMIDI();
  const urlParams = new URLSearchParams(window.location.search);
  const reqScenario = urlParams.get('scenario');
  const reqPreset = urlParams.get('preset');
  const reqTheme = urlParams.get('theme');
  const reqPage = parseInt(urlParams.get('page') || '0', 10) || 0;
  if (reqTheme && PAPER_THEMES[reqTheme]) {
    state.theme = reqTheme;
    document.body.setAttribute('data-theme', reqTheme);
  }
  if (urlParams.get('hitboxes') === '1') state.overlays.hitboxes = true;
  const labMatch = reqScenario ? ENGRAVER_LAB_SCENARIOS.find(s => s.id === reqScenario) : null;
  if (labMatch) {
    state.presetId = labMatch.id;
    state.dsl = labMatch.dsl;
    $('dsl-editor').value = labMatch.dsl;
    reEngrave();
  } else {
    loadPreset(reqPreset && PRESET_SCORES[reqPreset] ? reqPreset : 'bach_prelude');
  }
  state.fullDsl = $('dsl-editor').value; syncPartDropdown(state.fullDsl);
  if (reqPage > 0) goToPage(reqPage, false);
  if (urlParams.get('audit') === '1') {
    const report = runEngraverAudit();
    const elOut = $('audit-json-output');
    if (elOut) {
      elOut.textContent = JSON.stringify(report);
      elOut.setAttribute('data-audit-done', '1');
    }
  }

  // Async Rattle WASM SAB initialization (re-engraves immediately once SAB is live)
  urtextWasm.init('./urtext_engine.wasm?v=8').then((res) => {
    if (res.ok) {
      urtextWasm.initEkfTempo(state.bpm);
      reEngrave();
      refreshWasmTelemetry();
      showToast(`Rattle WASM SAB engine active (${(res.bytes / 1024).toFixed(1)} KB)`);
    } else {
      refreshWasmTelemetry();
    }
  }).catch(() => refreshWasmTelemetry());

