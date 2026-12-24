/* Music's desktop workspace. Uses the same player, library and persisted EQ as the mini player. */
"use strict";
const musicEqPresets={flat:[0,0,0,0,0,0,0,0,0,0],bass:[6,5,4,2,0,-1,-1,0,1,1],voice:[-3,-2,-1,0,2,3,4,3,0,-1],bright:[-2,-1,0,0,0,1,2,3,4,4]};
const musicEqLabels={flat:'Cân bằng',bass:'Bass ấm',voice:'Rõ giọng',bright:'Trong trẻo'};
const musicSettings=element('section','music-settings');musicSettings.id='musicSettings';musicSettings.hidden=true;
musicSettings.innerHTML=`<div class="ms-heading"><div><span class="eyebrow">NIMOVAY MUSIC</span><h1>Cài đặt</h1></div><span class="ms-caption">Âm thanh theo cách của bạn</span></div>
<div class="ms-tabs" role="tablist" aria-label="Cài đặt nhạc"></div><div id="msPanel" role="tabpanel" tabindex="0"></div>`;
$('content').append(musicSettings);
const musicSettingTabs=[['audio','Âm thanh cơ bản'],['equalizer','Equalizer (Nâng cao)'],['appearance','Giao diện'],['storage','Bộ nhớ đệm'],['account','Tài khoản'],['about','Giới thiệu']];
let musicSettingsTab='audio',musicSettingsBusy=false,musicSettingsPrevious='discover';
function musicGains(){return Array.isArray(state.eq_gains)&&state.eq_gains.length===10?state.eq_gains.slice():Array(10).fill(0);}
function musicCard(title,description){const card=element('section','ms-card');card.append(element('h2','',title));if(description)card.append(element('p','ms-description',description));return card;}
function musicSelect(label,options,value,onChange){const row=element('label','ms-field');row.append(element('span','',label));const select=element('select');for(const [key,title] of options){const option=element('option','',title);option.value=key;select.append(option);}select.value=value;select.onchange=()=>onChange(select.value);row.append(select);return row;}
function musicSwitch(label,checked,onChange){const row=element('label','ms-switch');const input=element('input');input.type='checkbox';input.checked=checked;input.onchange=()=>onChange(input.checked);row.append(element('span','',label),input);return row;}
musicSettingTabs.forEach(([key,label],index)=>{const tab=button(label,null,()=>openMusicSettings(key),'ms-tab');tab.id='msTab-'+key;tab.setAttribute('role','tab');tab.setAttribute('aria-controls','msPanel');tab.onkeydown=e=>{if(['ArrowLeft','ArrowRight','Home','End'].includes(e.key)){e.preventDefault();const next=e.key==='Home'?0:e.key==='End'?musicSettingTabs.length-1:(index+(e.key==='ArrowRight'?1:-1)+musicSettingTabs.length)%musicSettingTabs.length;openMusicSettings(musicSettingTabs[next][0]);$('msTab-'+musicSettingTabs[next][0]).focus();}};musicSettings.querySelector('.ms-tabs').append(tab);});
function openMusicSettings(tab=musicSettingsTab){
  if(musicSettings.hidden){musicSettingsPrevious=view==='settings'?'discover':view;requestVersion++;view='settings';toggleQueue(false);toggleNowPlaying(false);}
  musicSettingsTab=musicSettingTabs.some(([key])=>key===tab)?tab:'equalizer';
  document.body.classList.add('music-settings-open');document.body.dataset.musicView='settings';musicSettings.hidden=false;
  document.querySelectorAll('[data-nav],#localPlaylists .nav-item').forEach(b=>b.classList.remove('active'));$('navAudio').classList.add('active');
  musicSettings.querySelectorAll('[role=tab]').forEach(b=>{const selected=b.id==='msTab-'+musicSettingsTab;b.setAttribute('aria-selected',String(selected));b.tabIndex=selected?0:-1;});
  $('msPanel').setAttribute('aria-labelledby','msTab-'+musicSettingsTab);renderMusicSettings();$('content').scrollTop=0;
}
window.closeMusicSettings=()=>{musicSettings.hidden=true;document.body.classList.remove('music-settings-open');$('navAudio').classList.remove('active');};
async function commitMusicEq(enabled,gains){
  if(musicSettingsBusy)return;musicSettingsBusy=true;
  const focusedPreset=document.activeElement?.closest?.('#msPanel [data-eq-preset]')?.dataset?.eqPreset||null;
  try{const result=await invoke('music_set_eq',{enabled,gains});if(!result)throw new Error('Chưa lưu được Equalizer.');acceptState(result);}
  catch(error){toast(String(error));}
  finally{musicSettingsBusy=false;if(!musicSettings.hidden&&(musicSettingsTab==='equalizer'||musicSettingsTab==='audio')){renderMusicSettings();if(focusedPreset)$('msPanel')?.querySelector(`[data-eq-preset="${focusedPreset}"]`)?.focus();}if(!$('quickAudio').hidden)renderQuickAudio();}
}
function presetButtons(host,onChoose,gains){for(const [key,label] of Object.entries(musicEqLabels)){const b=button(label,null,()=>onChoose(key),'ms-chip');b.dataset.eqPreset=key;b.setAttribute('aria-pressed',String(musicEqPresets[key].every((v,i)=>Math.abs(v-Number(gains[i]))<0.05)));host.append(b);}}
function drawEqCurve(gains){const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');svg.setAttribute('viewBox','0 0 630 90');svg.setAttribute('preserveAspectRatio','none');svg.setAttribute('aria-label','Đường cong Equalizer, từ âm trầm đến âm cao');svg.setAttribute('role','img');for(const y of [15,45,75]){const line=document.createElementNS(svg.namespaceURI,'path');line.setAttribute('d',`M0 ${y}H630`);line.setAttribute('class','eq-grid');svg.append(line);}const points=gains.map((v,i)=>[15+i*600/9,45-v*2.5]);const path=document.createElementNS(svg.namespaceURI,'path');path.setAttribute('d',points.map(([x,y],i)=>`${i?'L':'M'}${x},${y}`).join(' '));path.setAttribute('class','eq-curve');svg.append(path);points.forEach(([x,y])=>{const dot=document.createElementNS(svg.namespaceURI,'circle');dot.setAttribute('cx',x);dot.setAttribute('cy',y);dot.setAttribute('r','3');svg.append(dot);});return svg;}
function renderMusicSettings(){
  const host=$('msPanel');host.replaceChildren();
  if(musicSettingsTab==='equalizer'){
    const gains=musicGains(),card=musicCard('Equalizer đồ họa 10 dải','Tinh chỉnh trực tiếp âm thanh đang phát. Tự chừa khoảng âm lượng để hạn chế méo tiếng.');
    card.append(musicSwitch('Bật Equalizer',!!state.eq_enabled,enabled=>commitMusicEq(enabled,musicGains())));
    const presets=element('div','ms-presets');presetButtons(presets,key=>commitMusicEq(true,musicEqPresets[key]),gains);card.append(presets);
    const graph=element('div','ms-graph');graph.append(drawEqCurve(gains));card.append(graph);
    const bands=element('div','ms-bands');['31','62','125','250','500','1k','2k','4k','8k','16k'].forEach((frequency,i)=>{
      const row=element('label','ms-band'),out=element('output','',`${gains[i]>0?'+':''}${gains[i]}`),slider=element('input');slider.type='range';slider.min='-12';slider.max='12';slider.step='1';slider.value=gains[i];slider.setAttribute('aria-label',`Cài đặt EQ ${frequency} Hz`);
      slider.oninput=()=>{out.textContent=`${Number(slider.value)>0?'+':''}${slider.value}`;const values=[...bands.querySelectorAll('input')].map(e=>Number(e.value));graph.replaceChildren(drawEqCurve(values));};
      slider.onchange=()=>commitMusicEq(!!state.eq_enabled,[...bands.querySelectorAll('input')].map(e=>Number(e.value)));
      row.append(out,slider,element('span','',frequency));bands.append(row);
    });card.append(bands,element('p','ms-footnote','−12 dB đến +12 dB · Thay đổi được lưu trên máy'));host.append(card);
  }else if(musicSettingsTab==='appearance'){
    const card=musicCard('Không gian âm nhạc','Chọn sắc thái riêng cho Music. Các trang cùng dùng một bố cục và màu nhấn.');
    card.append(musicSelect('Nền cửa sổ',[['auto','Theo giao diện ứng dụng'],['midnight','Xanh đêm'],['graphite','Xám than'],['ink','Đen sâu']],musicAppearance.tone,value=>{musicAppearance.tone=value;saveMusicAppearance();}));
    const colors=element('div','ms-colors');[['auto','Theo ứng dụng'],['cyan','Xanh ngọc'],['violet','Tím'],['orange','Cam'],['pink','Hồng']].forEach(([key,label])=>{const b=button(label,null,()=>{musicAppearance.accent=key;saveMusicAppearance();renderMusicSettings();},'ms-color');b.dataset.color=key;b.setAttribute('aria-pressed',String(musicAppearance.accent===key));b.append(element('i'));colors.append(b);});card.append(element('h3','','Màu nhấn'),colors);
    const preview=element('div','ms-preview');preview.append(artwork(state.current),element('div','',state.current?.title||'Nimovay Music'),element('span','','Một không gian cho những giai điệu bạn yêu'));card.append(preview);host.append(card);
  }else if(musicSettingsTab==='audio'){
    const card=musicCard('Điều khiển cơ bản & Tai thỏ','Chỉnh âm lượng phát nhạc, chọn preset âm thanh nhanh và chỉ định nguồn điều khiển hiển thị trên tai thỏ.');
    const row=element('label','ms-field');row.append(element('span','','Âm lượng Music'));const volume=element('input');volume.type='range';volume.min='0';volume.max='100';volume.value=Math.round((state.volume??.7)*100);volume.setAttribute('aria-label','Âm lượng trong cài đặt');volume.onchange=()=>fire('volume',{value:Number(volume.value)/100});row.append(volume);card.append(row);
    const srcHelp=element('p','ms-description','Lưu ý: "Tai thỏ điều khiển" chỉ thay đổi thanh điều khiển & ảnh bìa trên tai thỏ/widget, không đổi thiết bị loa hoặc tai nghe của Windows.');
    const presets=element('div','ms-presets');
    presetButtons(presets,key=>commitMusicEq(true,musicEqPresets[key]),musicGains());
    const eqShortcut=button('Mở tùy chỉnh chi tiết Equalizer 10 dải','sliders',()=>openMusicSettings('equalizer'),'secondary');
    card.append(
      musicSelect('Tai thỏ điều khiển',[['auto','Tự động theo nguồn đang phát'],['island','Chỉ Nhạc Nimovay'],['system','Chỉ ứng dụng phát khác']],state.source||'auto',value=>fire('source',{name:value})),
      srcHelp,
      musicSwitch('Lặp hàng đợi',!!state.repeat,()=>fire('repeat')),
      element('h3','','Chế độ âm thanh nhanh'),
      presets,
      eqShortcut
    );
    host.append(card);
  }else if(musicSettingsTab==='storage'){
    const card=musicCard('Bộ nhớ đệm nhạc','Dọn các tệp nhạc đã lưu tạm trên đĩa. Bài đang phát được giữ để tránh gián đoạn.');const clean=button('Dọn bộ nhớ đệm','trash',async()=>{clean.disabled=true;try{await action('clear_cache');toast('Đã dọn bộ nhớ đệm nhạc');}catch{}finally{clean.disabled=false;}},'secondary');card.append(clean);host.append(card);
  }else if(musicSettingsTab==='account'){
    const hasAnyAccount=!!(state.user||state.ytm_user);
    const parts=[];
    if(state.user?.username)parts.push(`SoundCloud: ${state.user.username}`);
    if(state.ytm_user?.name)parts.push(`YouTube Music: ${state.ytm_user.name}`);
    const title=parts.length?parts.join(' · '):'Tài khoản âm nhạc';
    const card=musicCard(title,'Đồng bộ bài đã thích và playlist trực tiếp từ SoundCloud hoặc YouTube Music.');
    card.append(button(hasAnyAccount?'Quản lý kết nối':'Kết nối tài khoản nhạc','user',openAccount,'primary'));
    host.append(card);
  }else{
    const card=musicCard('Nimovay','Người bạn đồng hành thông minh, mang sức sống đến Windows với AI, tiện ích tương tác, thú cưng ảo và khả năng cá nhân hóa.');const logo=element('img','ms-logo');logo.src='assets/island-logo.png';logo.alt='Nimovay';card.prepend(logo);card.append(button('Giấy phép & ghi công','external',()=>$('licenses').click(),'secondary'));host.append(card);
  }
}
let musicAppearance={tone:'auto',accent:'auto'};
try{const saved=JSON.parse(localStorage.getItem('nimovay.music.appearance')||'{}');if(['auto','midnight','graphite','ink'].includes(saved.tone))musicAppearance.tone=saved.tone;if(['auto','cyan','violet','orange','pink'].includes(saved.accent))musicAppearance.accent=saved.accent;}catch{}
function saveMusicAppearance(){document.body.dataset.musicTone=musicAppearance.tone;document.body.dataset.musicAccent=musicAppearance.accent;try{localStorage.setItem('nimovay.music.appearance',JSON.stringify(musicAppearance));}catch{}}
saveMusicAppearance();
$('navAudio').replaceChildren(icon('sliders'),document.createTextNode('Cài đặt âm nhạc'));$('navAudio').onclick=()=>openMusicSettings();
const quickAudio=element('aside','quick-audio');quickAudio.id='quickAudio';quickAudio.hidden=true;quickAudio.setAttribute('aria-label','Điều chỉnh âm thanh nhanh');
document.querySelector('.app').append(quickAudio);
const quickButton=button('Điều chỉnh âm thanh nhanh','sliders',()=>{const open=quickAudio.hidden;quickAudio.hidden=!open;quickButton.setAttribute('aria-expanded',String(open));if(open){toggleQueue(false);renderQuickAudio();quickAudio.classList.remove('is-open');requestAnimationFrame(()=>quickAudio.classList.add('is-open'));}else{quickAudio.classList.remove('is-open');}},'icon-button');quickButton.id='quickAudioButton';quickButton.setAttribute('aria-controls','quickAudio');quickButton.setAttribute('aria-expanded','false');$('openEq').before(quickButton);$('openEq').replaceChildren(document.createTextNode('EQ'));
// Visible labels keep the main tools discoverable without hovering.
for(const [id,label] of [['newPlaylist','Tạo playlist'],['toggleQueue','Hàng đợi'],['quickLyricsBtn','Lời bài hát'],['openNowPlaying','Đang phát'],['quickAudioButton','Âm thanh']]){
  const control=$(id);control.classList.add('labeled-control');control.append(element('span','control-label',label));
}
for(const [id,label] of [['shuffle','Trộn'],['previous','Trước'],['next','Sau'],['repeat','Lặp']]){
  $(id).append(element('span','transport-label',label));
}
document.querySelector('.volume').prepend(element('span','volume-label','Âm lượng'));
function closeQuickAudio(){quickAudio.classList.remove('is-open');quickAudio.hidden=true;quickButton.setAttribute('aria-expanded','false');}
function renderQuickAudio(){
  quickAudio.replaceChildren();
  const header=element('div','qa-header');
  header.append(element('h2','','Âm thanh nhanh'),button('Đóng âm thanh nhanh','close',()=>{closeQuickAudio();quickButton.focus();}));
  const volField=element('label','ms-field qa-volume');
  const volValue=Math.round((state.volume??.7)*100);
  const volText=element('span','',`Âm lượng · ${volValue}%`);
  const volRange=document.createElement('input');
  volRange.type='range';volRange.min='0';volRange.max='100';volRange.value=String(volValue);
  volRange.setAttribute('aria-label','Âm lượng nhanh');
  volRange.oninput=()=>{volText.textContent=`Âm lượng · ${volRange.value}%`;$('volume').value=volRange.value;};
  volRange.onchange=()=>fire('volume',{value:Number(volRange.value)/100});
  volField.append(volText,volRange);
  const srcSelect=musicSelect('Tai thỏ điều khiển',[['auto','Tự động theo nguồn đang phát'],['island','Chỉ Nhạc Nimovay'],['system','Chỉ ứng dụng khác']],state.source||'auto',value=>{$('source').value=value;fire('source',{name:value});});
  srcSelect.className='qa-field';
  const presets=element('div','ms-presets');
  presetButtons(presets,key=>commitMusicEq(true,musicEqPresets[key]),musicGains());
  quickAudio.append(header,volField,srcSelect,musicSwitch('Bật Equalizer',!!state.eq_enabled,enabled=>commitMusicEq(enabled,musicGains())),presets,button('Tất cả cài đặt âm thanh',null,()=>{closeQuickAudio();openMusicSettings('equalizer');},'quiet'));
}
document.addEventListener('pointerdown',e=>{if(!quickAudio.hidden&&!quickAudio.contains(e.target)&&!quickButton.contains(e.target))closeQuickAudio();});
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!quickAudio.hidden){closeQuickAudio();quickButton.focus();}});
const shuffle=button('Phát ngẫu nhiên','shuffle',()=>{const selection=tracks.slice(0,200);for(let i=selection.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[selection[i],selection[j]]=[selection[j],selection[i]];}if(selection[0])fire('play',{trackId:selection[0].id,ids:selection.map(t=>t.id)});},'secondary');shuffle.id='shuffleAll';$('playAll').after(shuffle);
const favoriteSearch=element('input','favorite-search');favoriteSearch.id='favoriteSearch';favoriteSearch.type='search';favoriteSearch.placeholder='Lọc bài hát yêu thích…';favoriteSearch.setAttribute('aria-label','Lọc bài hát yêu thích');favoriteSearch.maxLength=120;$('favoriteFilters').append(favoriteSearch);
favoriteSearch.oninput=()=>{const value=favoriteSearch.value.trim().toLocaleLowerCase('vi');$('results').querySelectorAll('.track-row').forEach(row=>row.hidden=!!value&&!row.querySelector('.track-meta').textContent.toLocaleLowerCase('vi').includes(value));};
// Filtering follows library refreshes without adding a polling timer.
new MutationObserver(()=>{if(view==='favorites'&&favoriteSearch.value)favoriteSearch.oninput();}).observe($('results'),{childList:true});
const returnBrowse=button('Trở về thư viện','arrowLeft',()=>musicSettingsPrevious==='artist'?window.openMusicArtist(currentPlaylist):navigate(musicSettingsPrevious==='local_playlist'?'collections':musicSettingsPrevious),'icon-button');returnBrowse.classList.add('ms-back');musicSettings.querySelector('.ms-heading').prepend(returnBrowse);
// The expanded player retains access to native window controls.
const npControls=element('div','window-controls');npControls.append(button('Thu nhỏ cửa sổ nhạc','minus',()=>currentWindow?.minimize()),button('Đóng cửa sổ nhạc','close',()=>currentWindow?.close()));document.querySelector('.np-header').append(npControls);
const artistProfile=element('section','music-artist-profile');artistProfile.id='artistProfile';$('trackListHeading').before(artistProfile);
window.openMusicArtist=async id=>{
  window.closeMusicSettings();closeQuickAudio();requestVersion++;const ticket=requestVersion;view='artist';currentPlaylist=id;tracks=[];hasMore=false;
  document.body.dataset.musicView='artist';document.querySelectorAll('[data-nav]').forEach(b=>b.classList.remove('active'));
  for(const name of ['moodBar','resumeShelf','discoveryCollections','discoverShelves','recommendationSections','favoriteFilters','collectionFilters','loadMore','playAll'])$(name).hidden=true;
  $('results').replaceChildren();artistProfile.replaceChildren();setHeading('NGHỆ SĨ','Hồ sơ nghệ sĩ','');status('Đang tải nghệ sĩ…');$('content').scrollTop=0;
  try{
    const result=await invoke('music_catalog',{section:'artist',query:null,offset:0,playlistId:id});
    if(ticket!==requestVersion)return;if(!result?.artist)throw new Error('Chưa tải được nghệ sĩ.');
    status('');const p=result.artist,meta=element('div','artist-info');meta.append(element('span','eyebrow',p.verified?'NGHỆ SĨ · ĐÃ XÁC MINH':'NGHỆ SĨ'),element('h1','',p.username));
    meta.append(element('p','artist-stats',`${Number(p.followers_count||0).toLocaleString('vi')} người theo dõi · ${Number(p.track_count||0).toLocaleString('vi')} bài hát${p.city?' · '+p.city:''}`));
    if(p.description)meta.append(element('p','artist-description',String(p.description).slice(0,700)));
    artistProfile.append(artwork({id:p.id,artwork_url:p.avatar_url}),meta);tracks=result.tracks||[];$('trackListHeading').hidden=false;$('trackListHeading').querySelector('h3').textContent='Bài hát nổi bật';renderTracks();
  }catch(error){if(ticket===requestVersion)status(String(error),true);}
};
let musicEqSignature='',musicAccountSignature='';
window.syncMusicSettings=()=>{
  const eq=JSON.stringify([state.eq_enabled,state.eq_gains]),account=JSON.stringify([state.user,state.ytm_user]);
  if(eq!==musicEqSignature){musicEqSignature=eq;if(!musicSettingsBusy){if(!musicSettings.hidden&&(musicSettingsTab==='equalizer'||musicSettingsTab==='audio')&&!$('msPanel').contains(document.activeElement))renderMusicSettings();if(!quickAudio.hidden)renderQuickAudio();}}
  if(account!==musicAccountSignature){musicAccountSignature=account;if(!musicSettings.hidden&&musicSettingsTab==='account')renderMusicSettings();}
};
