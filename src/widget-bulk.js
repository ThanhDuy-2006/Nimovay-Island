/* Batch edits use the same revision-aware widget save queue as individual edits. */
const bulkWidgetIds = new Set();
let bulkWidgetSaving = false;
function renderBulkWidgetControls(activeList) {
  for (const id of bulkWidgetIds) if (!placedWidgets.some(w=>w.id===id)) bulkWidgetIds.delete(id);
  let panel = document.getElementById('widgetBulkControls');
  if (!panel) {
    panel = document.createElement('section'); panel.id='widgetBulkControls'; panel.className='dwg-bulk';
    panel.setAttribute('aria-label','Chỉnh sửa nhiều widget');
    const themeOpts = (typeof WIDGET_COLOR_THEMES !== "undefined" && Array.isArray(WIDGET_COLOR_THEMES))
      ? WIDGET_COLOR_THEMES.map((t) => `<option value="${t.id}">${t.name}</option>`).join("")
      : "";
    panel.innerHTML=`<div class="dwg-bulk-heading"><strong>Chỉnh sửa nhiều widget</strong><span id="widgetBulkCount" role="status"></span></div>
      <div class="dwg-bulk-actions"><button type="button" class="dwe-btn" id="widgetBulkAll">Chọn tất cả</button><button type="button" class="dwe-btn" id="widgetBulkClear">Bỏ chọn</button></div>
      <label class="dwg-bulk-field">Kích thước<select id="widgetBulkSize" class="dwe-select"><option value="">Giữ nguyên</option><option value="sm">Nhỏ (S)</option><option value="md">Chuẩn (M)</option><option value="lg">Rộng (L)</option></select></label>
      <label class="dwg-bulk-field">Phong cách kính<select id="widgetBulkStyle" class="dwe-select"><option value="">Giữ nguyên</option><option value="inherit">Chung</option><option value="original">Original</option><option value="crystal">Crystal</option><option value="obsidian">Obsidian</option><option value="liquid_glass">Kính lỏng</option><option value="frameless">Không khung</option></select></label>
      ${themeOpts ? `<label class="dwg-bulk-field">Bộ phối màu nhanh<select id="widgetBulkPalette" class="dwe-select"><option value="">Tùy chọn bên dưới…</option>${themeOpts}</select></label>` : ""}
      <label class="dwg-bulk-field"><span><input type="checkbox" id="widgetBulkUseColor1"> Đổi màu chữ chính</span><input type="color" id="widgetBulkColor1" value="#ffffff" aria-label="Màu chính cho các widget đã chọn"></label>
      <label class="dwg-bulk-field"><span><input type="checkbox" id="widgetBulkUseColor2"> Đổi màu nhấn</span><input type="color" id="widgetBulkColor2" value="#ff896b" aria-label="Màu nhấn cho các widget đã chọn"></label>
      <label class="dwg-bulk-field"><span><input type="checkbox" id="widgetBulkUseColorBg"> Đổi màu nền thẻ</span><input type="color" id="widgetBulkColorBg" value="#151923" aria-label="Màu nền cho các widget đã chọn"></label>
      <label class="dwg-bulk-field"><span><input type="checkbox" id="widgetBulkUseColorMuted"> Đổi màu chữ phụ</span><input type="color" id="widgetBulkColorMuted" value="#b8c4d9" aria-label="Màu chữ phụ cho các widget đã chọn"></label>
      <label class="dwg-bulk-field"><span><input type="checkbox" id="widgetBulkUseOpacity"> Độ đậm nền (<b id="widgetBulkOpacityVal">0% (Trong suốt)</b>)</span><input type="range" id="widgetBulkOpacity" min="0" max="100" value="0" aria-label="Độ đậm nền cho các widget đã chọn"></label>
      <button type="button" class="dwe-btn primary" id="widgetBulkApply">Áp dụng cho widget đã chọn</button>`;
    activeList.before(panel);
    panel.querySelector('#widgetBulkAll').onclick=()=>{placedWidgets.forEach(w=>bulkWidgetIds.add(w.id));renderGallery();};
    panel.querySelector('#widgetBulkClear').onclick=()=>{bulkWidgetIds.clear();renderGallery();};
    panel.querySelector('#widgetBulkApply').onclick=()=>applyBulkWidgetEdits();
    panel.querySelector('#widgetBulkPalette')?.addEventListener('change',(e)=>{
      const pid=e.target.value;
      const preset=(typeof WIDGET_COLOR_THEMES !== "undefined" && Array.isArray(WIDGET_COLOR_THEMES))?WIDGET_COLOR_THEMES.find(t=>t.id===pid):null;
      if(!preset)return;
      const syncPair=(cbId,inpId,val)=>{const cb=panel.querySelector(cbId),inp=panel.querySelector(inpId);if(cb&&inp&&val){cb.checked=true;inp.value=val;}};
      syncPair('#widgetBulkUseColor1','#widgetBulkColor1',preset.color1);
      syncPair('#widgetBulkUseColor2','#widgetBulkColor2',preset.color2);
      syncPair('#widgetBulkUseColorBg','#widgetBulkColorBg',preset.colorBg);
      syncPair('#widgetBulkUseColorMuted','#widgetBulkColorMuted',preset.colorMuted);
    });
    ['1','2','Bg','Muted'].forEach(k=>panel.querySelector(`#widgetBulkColor${k}`)?.addEventListener('input',()=>{panel.querySelector(`#widgetBulkUseColor${k}`).checked=true;}));
    panel.querySelector('#widgetBulkOpacity')?.addEventListener('input',(e)=>{
      const raw=Number(e.target.value);
      const val=Number.isFinite(raw)?Math.max(0,Math.min(100,Math.round(raw))):100;
      const lbl=panel.querySelector('#widgetBulkOpacityVal');
      if(lbl)lbl.textContent=val===0?'0% (Trong suốt)':`${val}%`;
      const cb=panel.querySelector('#widgetBulkUseOpacity');
      if(cb)cb.checked=true;
    });
  }
  panel.hidden=!placedWidgets.length;
  panel.querySelector('#widgetBulkCount').textContent=`Đã chọn ${bulkWidgetIds.size}`;
  panel.querySelectorAll('button,input,select').forEach(e=>e.disabled=bulkWidgetSaving);
  panel.querySelector('#widgetBulkApply').disabled=bulkWidgetSaving||!bulkWidgetIds.size;
  activeList.querySelectorAll('.dwg-active-row').forEach((row,i)=>{
    const w=placedWidgets[i]; if(!w)return;
    row.classList.toggle('is-bulk-selected',bulkWidgetIds.has(w.id));
    const input=document.createElement('input'); input.type='checkbox';input.className='dwg-bulk-check';
    input.checked=bulkWidgetIds.has(w.id);input.disabled=bulkWidgetSaving;input.dataset.widgetId=w.id;
    input.setAttribute('aria-label',`Chọn ${w.title||getWidgetMeta(w.type).title} để chỉnh sửa nhiều`);
    input.onchange=()=>{input.checked?bulkWidgetIds.add(w.id):bulkWidgetIds.delete(w.id);renderGallery();};
    row.prepend(input);
  });
}
async function applyBulkWidgetEdits() {
  if(bulkWidgetSaving||!bulkWidgetIds.size)return false;
  const panel=document.getElementById('widgetBulkControls');if(!panel)return false;
  const size=panel.querySelector('#widgetBulkSize').value;
  const style=panel.querySelector('#widgetBulkStyle')?.value||'';
  const colors={};
  ['1','2','Bg','Muted'].forEach(k=>{if(panel.querySelector(`#widgetBulkUseColor${k}`)?.checked)colors[`color${k}`]=panel.querySelector(`#widgetBulkColor${k}`).value;});
  const palSel=panel.querySelector('#widgetBulkPalette')?.value;
  if(palSel)colors.colorPreset=palSel;
  const useOpacity=Boolean(panel.querySelector('#widgetBulkUseOpacity')?.checked);
  const rawBulkOp=Number(panel.querySelector('#widgetBulkOpacity')?.value);
  const bulkOpacity=useOpacity&&Number.isFinite(rawBulkOp)?Math.max(0,Math.min(100,Math.round(rawBulkOp))):null;
  if(!size&&!style&&!Object.keys(colors).length&&bulkOpacity===null){showUndoToast('Chọn kích thước, kiểu kính, màu sắc hoặc độ đậm nền cần đổi',false);return false;}
  const before=JSON.parse(JSON.stringify(placedWidgets));
  const count=placedWidgets.filter(w=>bulkWidgetIds.has(w.id)).length;
  placedWidgets=placedWidgets.map(w=>{
    if(!bulkWidgetIds.has(w.id))return w;
    const next={...w,opts:{...w.opts,...colors}};
    if(size){next.size=size;next.monitorLayouts=Object.fromEntries(Object.entries(w.monitorLayouts||{}).map(([id,l])=>[id,{...l,size}]));}
    if(style){next.style=style;}
    if(bulkOpacity!==null){next.opacity=bulkOpacity;}
    return next;
  });
  const applied=JSON.stringify(placedWidgets);bulkWidgetSaving=true;renderWidgets();renderGallery();
  try {
    const saved=await saveWidgetsData();
    if(!saved){if(JSON.stringify(placedWidgets)===applied){placedWidgets=before;renderWidgets();}return false;}
    showUndoToast(`Đã chỉnh kích thước và màu cho ${count} widget`,false);return true;
  } finally {bulkWidgetSaving=false;renderGallery();}
}
