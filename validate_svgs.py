import xml.etree.ElementTree as ET

svg_lens = '''<svg class="cat-rich-icon" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <circle cx="16" cy="16" r="14" fill="#1e202e" stroke="#ff6b00" stroke-width="2"/>
  <circle cx="16" cy="16" r="10.5" fill="#11131c" stroke="#4a4d65" stroke-width="1.5"/>
  <circle cx="16" cy="16" r="7.5" fill="#0284c7"/>
  <circle cx="16" cy="16" r="3.5" fill="#08080c" stroke="#ff8533" stroke-width="1"/>
  <path d="M12 10C13.2 9.2 14.5 8.8 16 8.8C18.5 8.8 20.8 10 22 12" stroke="#38bdf8" stroke-width="1.5" stroke-linecap="round" opacity="0.8"/>
</svg>'''

svg_tripod = '''<svg class="cat-rich-icon" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="11" y="4" width="10" height="4" rx="1.5" fill="#ff6b00"/>
  <path d="M11 6H6C5.4 6 5 5.6 5 5" stroke="#94a3b8" stroke-width="1.8" stroke-linecap="round"/>
  <rect x="13.5" y="8" width="5" height="3" rx="1" fill="#475569"/>
  <circle cx="16" cy="9.5" r="1.5" fill="#ff8533"/>
  <path d="M14 11L7 27" stroke="#cbd5e1" stroke-width="2.2" stroke-linecap="round"/>
  <path d="M16 11V27" stroke="#94a3b8" stroke-width="2.2" stroke-linecap="round"/>
  <path d="M18 11L25 27" stroke="#cbd5e1" stroke-width="2.2" stroke-linecap="round"/>
  <path d="M10.5 19H21.5" stroke="#ff6b00" stroke-width="1.5" stroke-linecap="round"/>
  <circle cx="7" cy="27.5" r="1.5" fill="#0f172a"/>
  <circle cx="16" cy="27.5" r="1.5" fill="#0f172a"/>
  <circle cx="25" cy="27.5" r="1.5" fill="#0f172a"/>
</svg>'''

svg_stabilizer = '''<svg class="cat-rich-icon" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="10" y="4" width="13" height="8" rx="2" fill="#1e293b" stroke="#64748b" stroke-width="1.2"/>
  <circle cx="16.5" cy="8" r="2.5" fill="#0f172a" stroke="#ff6b00" stroke-width="1"/>
  <circle cx="16.5" cy="8" r="1" fill="#38bdf8"/>
  <path d="M8 9H10V14C10 15.1 10.9 16 12 16H20C21.1 16 22 15.1 22 14V9H24" stroke="#ff6b00" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
  <circle cx="16" cy="17.5" r="2" fill="#334155" stroke="#ff8533" stroke-width="1"/>
  <rect x="14" y="19" width="4" height="8.5" rx="1.5" fill="#1e293b" stroke="#94a3b8" stroke-width="1.2"/>
  <line x1="15" y1="22" x2="17" y2="22" stroke="#475569" stroke-width="1"/>
  <line x1="15" y1="24" x2="17" y2="24" stroke="#475569" stroke-width="1"/>
  <path d="M12 28L14 27.5H18L20 28" stroke="#64748b" stroke-width="1.8" stroke-linecap="round"/>
</svg>'''

for s in [svg_lens, svg_tripod, svg_stabilizer]:
    ET.fromstring(s)
print('XML Validated!')
