/* Widget-only collections reconstructed from the user's nine video references.
 * No video, wallpaper, external branding or static song data is shipped.
 */
const REFERENCE_WIDGET_PRESETS = [
  {id:'paper_jade',title:'Giấy Ngọc',source:'05',ink:'#333a37',accent:'#a8c53b',tone:'light',desc:'Lịch ghép chữ viết tay, ngày lớn và nhãn nhạc gọn.',items:[
    ['month','editorial-calendar',1460,66,380,300],['mist_listening','listening',1500,525,300,116],['quote','quote',1500,400,330,85]]},
  {id:'midnight_blue',title:'Dạ Lam',source:'110',ink:'#ffffff',accent:'#b9cfff',desc:'Thứ thư pháp, giờ nét cọ, ngày đỏ và nhạc ở góc trái.',items:[
    ['mist_rail','rail',24,60,52,230],['robot_day','script-day',100,52,590,100],['digital','brush-time',860,48,370,105],['quote','quote',170,165,440,85],['mist_listening','listening',1550,90,300,116],['bloom_media','wave',150,865,520,70],['media','player',210,947,460,125],['robot_date','poster-date',1510,750,330,270]]},
  {id:'silver_autumn',title:'Thu Ngân',source:'120',ink:'#ffffff',accent:'#b71736',desc:'Ngày tháng poster, đồng hồ nét cọ và thứ viết tay ở giữa.',items:[
    ['mist_rail','rail',24,72,52,230],['digital','brush-time',110,45,350,100],['robot_day','script-day',575,225,690,125],['robot_date','poster-date',120,390,330,270],['quote','quote',170,150,400,80],['mist_listening','listening',1550,80,300,116],['media','player',180,840,470,130]]},
  {id:'emerald_stream',title:'Suối Ngọc',source:'27',ink:'#f2fff6',accent:'#b8e633',desc:'Giờ chữ mảnh hai màu, lịch góc phải và phổ âm xanh.',items:[
    ['digital','thin-time',775,110,400,140],['month','script-calendar',1510,58,340,290],['robot_date','poster-date',1530,380,330,270],['mist_visualizer','bars',600,890,600,125]]},
  {id:'forest_glow',title:'Mộc Quang',source:'38',ink:'#ffffff',accent:'#f3f1c8',desc:'Thứ thư pháp trên cao, ngày lớn và cột phím tắt nhỏ.',items:[
    ['robot_day','script-day',580,64,650,120],['mist_listening','listening',1480,90,300,116],['robot_date','poster-date',1515,340,330,270],['mist_rail','rail',1530,650,52,230],['quote','quote',1440,900,400,110]]},
  {id:'woodland_poem',title:'Rừng Thơ',source:'43',ink:'#dcf4b2',accent:'#b8dc60',desc:'Ngày tháng nét viết tay, thứ dọc, lịch và nhạc tối giản.',items:[
    ['battery','battery-line',24,26,270,45],['robot_date','poem-date',740,160,470,350],['digital','small-time',820,62,290,70],['month','script-calendar',1520,65,330,300],['quote','quote',670,780,580,100],['mond_media','text-player',710,930,520,105]]},
  {id:'scarlet_night',title:'Hồng Dạ',source:'48',ink:'#ffffff',accent:'#a80e28',desc:'Thứ giãn chữ hình học, lời bài hát ba dòng và ngày đỏ.',items:[
    ['robot_day','spaced-day',220,48,600,90],['quote','quote',250,150,500,105],['mond_media','lyrics',1270,105,580,300],['media','player',1370,440,450,130],['robot_date','poster-date',1390,710,350,290]]},
  {id:'sky_glass',title:'Thiên Thanh',source:'64',ink:'#27312e',accent:'#8de0c3',tone:'light',desc:'Đồng hồ viên thuốc, lịch ghép chữ và trình phát kính nhỏ.',items:[
    ['digital','pill-time',820,56,320,90],['month','editorial-calendar',1480,76,365,300],['mist_listening','listening',1490,440,300,116],['quote','quote',680,165,560,100],['media','player',1210,855,490,140]]},
  {id:'crimson_cloud',title:'Xích Vân',source:'67',ink:'#ffffff',accent:'#e85076',desc:'Thứ viết tay, giờ nét cọ, sóng nhạc và ngày hồng lớn.',items:[
    ['quote','label',30,42,240,85],['robot_day','script-day',620,50,650,105],['digital','brush-time',820,180,340,100],['quote','quote',680,310,560,95],['media','player',125,380,465,130],['bloom_media','wave',75,550,570,90],['robot_date','poster-date',145,720,350,290]]}
];

const REFERENCE_WIDGET_STYLES = new Set(REFERENCE_WIDGET_PRESETS.flatMap(p=>p.items.map(item=>item[1])));
function getReferenceWidgetMetrics(w){
  if(!REFERENCE_WIDGET_STYLES.has(w?.opts?.refStyle))return null;
  const size={sm:.8,md:1,lg:1.2}[w.size]||1;
  const width=Math.max(40,Math.min(800,Number(w.opts.refWidth)||300));
  const height=Math.max(30,Math.min(500,Number(w.opts.refHeight)||150));
  const monitor=typeof getCurrentMonitorId==='function'?getCurrentMonitorId():'';
  const scale=Math.max(.25,Math.min(1.6,(Number(w.opts.refMonitorScales?.[monitor])||Number(w.opts.refScale)||1)*size,(innerWidth-24)/width));
  return {width,height,scale,cardW:width*scale,cardH:height*scale};
}
function buildReferenceCollectionWidgets(id,monId,bounds,stamp=Date.now()){
  const preset=REFERENCE_WIDGET_PRESETS.find(p=>p.id===id);if(!preset)return [];
  const scale=Math.max(.25,Math.min(bounds.w/1920,(bounds.h-40)/1080,1.35));
  return preset.items.map(([type,refStyle,x,y,refWidth,refHeight],i)=>{
    const px=Math.max(8,Math.min(bounds.w-refWidth*scale-8,x*scale));
    const py=Math.max(32,Math.min(bounds.h-refHeight*scale-8,32+y*scale));
    return {id:`collection_${id}_${encodeURIComponent(monId)}_${stamp}_${i}`,type,x:Math.round(px),y:Math.round(py),size:'md',style:'frameless',
      title:refStyle==='label'?'Nimovay':'',displayMode:'single',monitorIds:[monId],monitorLayouts:{[monId]:{x:Math.round(px),y:Math.round(py),size:'md'}},userPinnedMonitors:true,
      opts:{collectionId:id,collectionSlot:i,refStyle,refWidth,refHeight,refScale:scale,refMonitorScales:{[monId]:scale},color1:preset.ink,color2:(id==='midnight_blue'&&refStyle==='poster-date'?'#b71736':preset.accent),lang:'en',hour12:false,
        quote:'Giữ một khoảng bình yên cho chính mình.',author:'Nimovay'}};
  });
}
function buildReferencePresetWidgets(id,monId=getCurrentMonitorId(),stamp=Date.now()){
  return buildReferenceCollectionWidgets(id,monId,getMonitorLogicalBounds(getMonitorById(monId)),stamp).map((w,i)=>normalizeWidget(w,i));
}
// One logical widget across monitors, with separate geometry and scale per screen.
// Legacy IDs encode the collection slot; never infer links from widget type alone.
function linkReferenceWidgetInstances(list){
  const groups=new Map(),result=[];let changed=false;
  for(const original of list){
    const preset=REFERENCE_WIDGET_PRESETS.find(p=>p.id===original.opts?.collectionId);
    const slot=Number.isInteger(original.opts?.collectionSlot)?original.opts.collectionSlot:
      preset&&original.id?.startsWith(`collection_${preset.id}_`)?Number(original.id.match(/_(\d+)$/)?.[1]??-1):-1;
    const spec=preset?.items[slot];
    if(!spec||spec[0]!==original.type||spec[1]!==original.opts?.refStyle||!original.monitorIds?.length){result.push(original);continue;}
    const key=`${preset.id}:${slot}`;
    const existing=(groups.get(key)||[]).find(w=>!w.monitorIds.some(id=>original.monitorIds.includes(id)));
    if(!existing){
      // Copy before linking so snapshot baselines and in-flight saves remain immutable.
      const w={...original,monitorIds:[...original.monitorIds],monitorLayouts:{...original.monitorLayouts},opts:{...original.opts,collectionSlot:slot,refMonitorScales:{...original.opts.refMonitorScales}}};
      for(const mon of w.monitorIds)if(!Number.isFinite(w.opts.refMonitorScales[mon]))w.opts.refMonitorScales[mon]=Number(w.opts.refScale)||1;
      if(JSON.stringify(w)!==JSON.stringify(original))changed=true;
      result.push(w);groups.set(key,[...(groups.get(key)||[]),w]);continue;
    }
    existing.monitorIds.push(...original.monitorIds);
    existing.monitorLayouts={...existing.monitorLayouts,...original.monitorLayouts};
    for(const mon of original.monitorIds)existing.opts.refMonitorScales[mon]=Number(original.opts.refMonitorScales?.[mon])||Number(original.opts.refScale)||1;
    existing.displayMode='selected';existing.syncLayout=existing.syncLayout!==false&&original.syncLayout!==false;
    changed=true;
  }
  return {widgets:changed?result:list,changed};
}
function removeWidgetsFromMonitors(current,targets,monitors){
  const allIds=monitors.map((m,i)=>m.id||`IDX:${m.index??i}`);
  const primary=monitors.find(m=>m.primary)?.id||allIds[0];
  return current.flatMap(w=>{
    const original=w.displayMode==='all'?allIds:w.monitorIds?.length?w.monitorIds:[w.themeMonitorId||primary];
    if(!original.some(mon=>targets.includes(mon)))return [w];
    const ids=original.filter(mon=>!targets.includes(mon));
    if(!ids.length)return [];
    const layouts=Object.fromEntries(Object.entries(w.monitorLayouts||{}).filter(([mon])=>ids.includes(mon)));
    const opts={...w.opts};if(opts.refMonitorScales)opts.refMonitorScales=Object.fromEntries(Object.entries(opts.refMonitorScales).filter(([mon])=>ids.includes(mon)));
    const first=layouts[ids[0]]||{};
    return [{...w,...first,opts,monitorIds:ids,monitorLayouts:layouts,themeMonitorId:ids.includes(w.themeMonitorId)?w.themeMonitorId:null,displayMode:ids.length>1?'selected':'single'}];
  });
}
function mergeReferenceCollectionWidgets(current,id,targets,monitors,stamp=Date.now()){
  if(!REFERENCE_WIDGET_PRESETS.some(p=>p.id===id))throw new Error('Bộ widget không tồn tại');
  const kept=removeWidgetsFromMonitors(current,targets,monitors);
  return linkReferenceWidgetInstances([...kept,...[...new Set(targets)].flatMap(monId=>{
    const mon=monitors.find((m,i)=>(m.id||`IDX:${i}`)===monId);
    if(!mon)throw new Error('Không tìm thấy màn hình đã chọn');
    const sf=Number.isFinite(mon.scale_factor)&&mon.scale_factor>.25?mon.scale_factor:1;
    return buildReferenceCollectionWidgets(id,monId,{w:Math.max(640,Math.round(mon.width/sf)),h:Math.max(480,Math.round(mon.height/sf))},stamp);
  })]).widgets;
}
async function applyReferenceWidgetPreset(id){
  const preset=REFERENCE_WIDGET_PRESETS.find(p=>p.id===id);if(!preset)return false;
  const targets=[...new Set(selectedThemeMonitorIds.length?selectedThemeMonitorIds:[getCurrentMonitorId()])];
  const before=JSON.parse(JSON.stringify(placedWidgets));
  const kept=removeWidgetsFromMonitors(placedWidgets,targets,themeMonitors);
  placedWidgets=linkReferenceWidgetInstances([...kept,...targets.flatMap(mon=>buildReferencePresetWidgets(id,mon))]).widgets;
  const applied=JSON.stringify(placedWidgets);
  renderWidgets();
  const saved=await saveWidgetsData();
  if(!saved){
    if(JSON.stringify(placedWidgets)===applied){placedWidgets=before;renderWidgets();}
    return false;
  }
  await invoke('sync_widget_windows').catch(()=>{});
  renderGallery();
  showUndoToast(`Đã thay bộ widget bằng ${preset.title} · Giữ nguyên hình nền`,false);
  return true;
}
function renderReferenceWidgetCollections(host){
  const section=document.createElement('section');section.className='dwg-reference-collections';
  const title=document.createElement('h3');title.textContent='Bộ sưu tập widget';
  const note=document.createElement('p');note.textContent='9 bố cục chỉ gồm widget. Thay toàn bộ widget trên màn đã chọn, giữ nguyên hình nền.';
  section.append(title,note);
  for(const preset of REFERENCE_WIDGET_PRESETS){
    const button=document.createElement('button');button.type='button';button.className='dwg-reference-card';button.dataset.collectionId=preset.id;
    const image=document.createElement('img');image.src=`assets/widget-collections/${preset.id}.webp`;image.alt=`Bố cục widget ${preset.title}`;image.loading='lazy';image.width=640;image.height=360;
    const label=document.createElement('span');label.className='dwg-reference-label';label.textContent=preset.title;
    const count=document.createElement('span');count.className='dwg-reference-count';count.textContent=`${preset.items.length} widget · Không đổi nền`;
    const desc=document.createElement('span');desc.className='dwg-reference-desc';desc.textContent=preset.desc;
    const action=document.createElement('span');action.className='dwg-reference-action';action.textContent='Thay bộ widget';
    button.append(image,label,count,desc,action);
    button.addEventListener('click',async()=>{if(button.disabled)return;button.disabled=true;try{await applyReferenceWidgetPreset(preset.id);}finally{button.disabled=false;}});
    section.append(button);
  }
  host.append(section);
}

function buildReferenceWidgetHtml(w,now){
  const opts=w.opts||{},style=opts.refStyle;
  if(!REFERENCE_WIDGET_STYLES.has(style))return null;
  // Existing interactive widgets retain their tested renderers and event handlers.
  if(['rail','listening','bars'].includes(style))return null;
  const pad=n=>String(n).padStart(2,'0');
  const lang=opts.lang==='vi'?'vi':'en';
  const day=now.toLocaleDateString(lang==='vi'?'vi-VN':'en-US',{weekday:'long'});
  const month=now.toLocaleDateString(lang==='vi'?'vi-VN':'en-US',{month:'long'});
  const n=now.getDate(),ordinal=(n%100>=11&&n%100<=13)?'TH':({1:'ST',2:'ND',3:'RD'}[n%10]||'TH');
  const date=pad(n),hour=opts.hour12?(now.getHours()%12||12):now.getHours();
  const time=`${pad(hour)}:${pad(now.getMinutes())}`;
  let html='';
  if(['brush-time','small-time','pill-time'].includes(style))html=`<div class="ref-time">${time}</div>`;
  else if(style==='thin-time')html=`<div class="ref-thin-time"><span>${pad(hour)}</span><span>${pad(now.getMinutes())}</span></div>`;
  else if(['script-day','spaced-day'].includes(style))html=`<div class="ref-day">${escapeHtml(day)}</div>`;
  else if(style==='poster-date')html=`<div class="ref-poster-number">${date}</div><div class="ref-poster-over"><strong>${escapeHtml(month)}</strong><span>${time}</span></div><span class="ref-week-vertical">${escapeHtml(day)}</span>`;
  else if(style==='poem-date')html=`<div class="ref-poem-day">${date}<small>${ordinal}</small></div><div class="ref-poem-month">${escapeHtml(month)}</div><div class="ref-poem-week">${escapeHtml(day.toUpperCase())}</div>`;
  else if(style==='quote')html=`<div class="ref-quote-text">${escapeHtml(opts.quote||'Giữ một khoảng bình yên cho chính mình.')}</div><div class="ref-author">${escapeHtml(opts.author||'Nimovay')}</div>`;
  else if(style==='label')html=`<div class="ref-label-text">${escapeHtml(w.title||'Nimovay')}</div>`;
  else if(['editorial-calendar','script-calendar'].includes(style)){
    const first=new Date(now.getFullYear(),now.getMonth(),1),days=new Date(now.getFullYear(),now.getMonth()+1,0).getDate();
    const offset=(first.getDay()+6)%7;
    const cells=Array.from({length:offset},()=>'<span></span>').join('')+Array.from({length:days},(_,i)=>`<span class="${i+1===now.getDate()?'is-today':''}">${i+1}</span>`).join('');
    html=`<div class="ref-calendar-heading">${escapeHtml(month)}</div><div class="ref-calendar-grid">${['M','T','W','T','F','S','S'].map(d=>`<b>${d}</b>`).join('')}${cells}</div>`;
    if(style==='editorial-calendar')html+=`<div class="ref-calendar-date">${date}</div><div class="ref-calendar-script">${escapeHtml(month)}</div><div class="ref-calendar-week">${escapeHtml(day)}</div>`;
  }else if(style==='battery-line'){
    const n=Math.max(0,Math.min(100,Number(hwSnapshot.battery_pct)||0));
    html=`<div class="ref-battery">${widIcon('battery')}<span>${n}%</span>${hwSnapshot.is_charging?'<small>Đang sạc</small>':''}</div>`;
  }else if(style==='wave'){
    html='<div class="wc-bloom-wave"><svg viewBox="0 0 480 48" preserveAspectRatio="none" aria-hidden="true"><polyline points="0,24 480,24" /></svg></div>';
  }else if(['player','text-player','lyrics'].includes(style)){
    const session=!!widgetMedia?.has_session;
    const {artist,title}=cleanMediaArtistTitle(session?widgetMedia:null);
    const controls=`<div class="ref-media-controls">${[['prev','Bài trước'],['play_pause',widgetMedia?.playing?'Tạm dừng':'Phát'],['next','Bài tiếp']].map(([action,label])=>`<button class="wc-media-btn" type="button" data-media-act="${action}" aria-label="${label}" ${session?'':'disabled'}>${widIcon(action==='play_pause'?(widgetMedia?.playing?'pause':'play'):action,'dw-svg-sm')}</button>`).join('')}</div>`;
    if(style==='lyrics')html='<div class="ref-lyric-lines" aria-live="off"><p data-ref-line="prev"></p><p data-ref-line="current">Đang chờ lời bài hát</p><p data-ref-line="next"></p></div>';
    else html=`${style==='player'?`<div class="wc-media-art ref-media-art">${widIcon('media')}</div>`:''}<div class="ref-media-meta"><strong>${escapeHtml(title||'Chưa phát nhạc')}</strong><span>${escapeHtml(artist||'Mở nhạc để bắt đầu')}</span>${controls}</div>`;
  }
  return `<div class="wc-reference ref-${style}" style="--ref-month-scale:${Math.min(1,5/month.length).toFixed(3)};--ref-poster-month-scale:${Math.min(1,7/month.length).toFixed(3)}">${html}</div>`;
}

let referenceLyrics={key:'',lines:[],requestedAt:0,ready:false};
let cachedRefLyricGroups=null;
let lastRefLyricSig='';
let refLyricTimer=null;
function stopReferenceLyricsTimer(){
  if(refLyricTimer){clearTimeout(refLyricTimer);refLyricTimer=null;}
}
function invalidateRefLyricCache(){
  cachedRefLyricGroups=null;
  lastRefLyricSig='';
  stopReferenceLyricsTimer();
}
function syncReferenceLyricsInPlace(){
  stopReferenceLyricsTimer();
  if(isDesktopPaused||(typeof document!=='undefined'&&document.hidden))return;
  if(!cachedRefLyricGroups||cachedRefLyricGroups.some(g=>!g.node.isConnected)){
    const found=document.querySelectorAll('.ref-lyric-lines');
    cachedRefLyricGroups=Array.from(found).map(node=>({node,lines:Array.from(node.querySelectorAll('[data-ref-line]'))}));
    lastRefLyricSig='';
  }
  if(!cachedRefLyricGroups.length)return;
  const key=widgetMedia?.has_session?`${widgetMedia.title||''}|${widgetMedia.artist||''}`:'';
  if(key!==referenceLyrics.key){referenceLyrics={key,lines:[],requestedAt:0,ready:false};lastRefLyricSig='';}
  if(key&&!referenceLyrics.ready&&Date.now()-referenceLyrics.requestedAt>5000){
    referenceLyrics.requestedAt=Date.now();emit('island-widget-lyrics-request',{key}).catch(()=>{});
  }
  const position=getMediaLivePosSecs();
  const lines=referenceLyrics.lines;
  let index=-1;for(let i=0;i<lines.length&&lines[i].time<=position;i++)index=i;
  const sig=`${key}|${index}|${referenceLyrics.ready?1:0}|${lines.length}|${cachedRefLyricGroups.length}`;
  if(sig!==lastRefLyricSig){
    lastRefLyricSig=sig;
    const text={prev:lines[index-1]?.text||'',current:lines[index]?.text||(!key?'Chưa phát nhạc':lines.length?'Nhạc dạo':referenceLyrics.ready?'Chưa có lời cho bài hát này':'Đang tải lời bài hát…'),next:lines[index+1]?.text||''};
    cachedRefLyricGroups.forEach(group=>group.lines.forEach(line=>{const value=text[line.dataset.refLine]||'';if(line.textContent!==value)line.textContent=value;}));
  }
  if(key&&widgetMedia?.playing){
    if(lines.length){
      const nextLine=lines[index+1];
      const dur=Number(widgetMedia.duration_secs)||0;
      if(nextLine&&(dur<=0||nextLine.time<=dur+0.5)){
        const waitMs=Math.max(16,Math.min(30000,Math.ceil((nextLine.time-position)*1000)+12));
        refLyricTimer=setTimeout(syncReferenceLyricsInPlace,waitMs);
      }
    }else if(!referenceLyrics.ready){
      const retryMs=Math.max(200,5050-(Date.now()-referenceLyrics.requestedAt));
      refLyricTimer=setTimeout(syncReferenceLyricsInPlace,retryMs);
    }
  }
}
