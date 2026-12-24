#!/usr/bin/env python3
"""One-time generator for worldpack/2026-12.

Reads the nation roster from the design document plus Natural Earth, and writes
nations.yaml and bases.yaml. After the first run the YAML is the source of truth:
edit it by pull request, do not re-run this over reviewed data.

Usage: pack_bootstrap.py <natural-earth-dir> <out-dir>
"""
import math, re, sys, zlib
from pathlib import Path
import shapefile, yaml
from shapely.geometry import shape, Point
from shapely.ops import nearest_points
from shapely.strtree import STRtree

NE, OUT = Path(sys.argv[1]), Path(sys.argv[2])
ROSTER = (Path(__file__).parent / 'roster_gdd.txt').read_text().replace('’', "'")

# ---------------------------------------------------------------- roster
NAME2ISO = {
 'United States':'USA','DR Congo':'COD','Congo':'COG',"Côte d'Ivoire":'CIV','Bahamas':'BHS','Micronesia':'FSM',
 'Serbia':'SRB','Tanzania':'TZA','Timor-Leste':'TLS','Türkiye':'TUR','Vatican City':'VAT','Eswatini':'SWZ',
 'São Tomé and Príncipe':'STP','Palestine':'PSE','Kosovo':'XKX','South Sudan':'SSD','North Macedonia':'MKD','Cabo Verde':'CPV',
}
NE_FIX = {'PSX':'PSE','KOS':'XKX','SDS':'SSD'}   # Natural Earth ADM0_A3 -> our id

def rd(name, enc='utf-8'):
    r = shapefile.Reader(str(NE/name/f'{name}.shp'), encoding=enc)
    return list(zip(r.records(), r.shapes()))

countries = rd('ne_10m_admin_0_countries')
ne = {}
for rec, shp in countries:
    a3 = NE_FIX.get(rec['ADM0_A3'], rec['ADM0_A3'])
    ne[a3] = (rec, shape(shp.__geo_interface__))
byname = {}
for a3, (rec, _) in ne.items():
    for f in ('ADMIN', 'NAME', 'NAME_LONG'):
        byname.setdefault(rec[f].strip('\0 '), a3)
def iso(name):
    return NAME2ISO.get(name) or byname[name]

nations = {}
def add(name, tier, m, s, u, f, b, nukes=0, groups=(), host=None):
    i = iso(name)
    assert i in ne, (name, i)
    nations[i] = dict(id=i, name=name, tier=tier, forces=dict(missiles=m, ships=s, subs=u, fighters=f, bombers=b),
                      nukes=nukes, groups=[g for g in groups if g and g != 'None'], navy_host=host)

lines = ROSTER.splitlines()
tier = 0
for ln in lines:
    mt = re.match(r'Tier (\d)', ln)
    if mt: tier = int(mt.group(1))
    if tier in (1, 2, 3):
        ln2 = ln.replace('United        4         6', 'United Kingdom  4  6')
        m = re.match(r'^(\S.*?)\s{2,}(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s+(.*)$', ln2)
        if not m: continue
        nm, *nums, rest = m.groups()
        nums = list(map(int, nums))
        if tier < 3:
            nk, al = re.match(r'(\d+)\s+(.*)$', rest).groups()
            add(nm, tier, *nums, nukes=int(nk), groups=[x.strip() for x in al.split(',')])
        else:
            al, host = re.split(r'\s{2,}', rest.strip())
            add(nm, tier, *nums, groups=[x.strip() for x in al.split(',')], host=None if host == 'Own port' else host)
text = re.sub(r'\n\s+\d+ / 40', '', ROSTER)
def lst(tier, start):
    t = text.split(f'Tier {tier} -')[1]
    t = t.split(start)[1].split('.\n')[0]
    return re.split(r',\s+(?![^(]*\))', ' '.join(t.split(':', 1)[1].split()).rstrip('.'))
for tier in (4, 5):
    for land in (False, True):
        for e in lst(tier, 'Landlocked (' if land else 'With an ocean coast ('):
            host = None
            if land: e, host = e.rsplit(' - ', 1)
            m = re.match(r'(.+?)(?: \((.*)\))?$', e)
            nm, gs = m.group(1), (m.group(2) or '').split(', ')
            f = (2,1,1,1,1) if tier == 4 else (1,1,1,1,1)
            if nm == 'Iceland': f = (1,2,1,1,1)
            add(nm, tier, *f, groups=gs, host=host)
for n in nations.values():
    if n['navy_host']: n['navy_host'] = iso(n['navy_host'])
assert len(nations) == 197, len(nations)
total = sum(sum(n['forces'].values()) for n in nations.values())
print('nations', len(nations), 'units', total, 'landlocked', sum(1 for n in nations.values() if n['navy_host']), 'nukes', sum(n['nukes'] for n in nations.values()))
assert total == 1876

# ---------------------------------------------------------------- blocs beyond the roster
G = dict(
 ARAB='DZA BHR COM DJI EGY IRQ JOR KWT LBN LBY MRT MAR OMN PSE QAT SAU SOM SDN SYR TUN ARE YEM',
 ASEAN='BRN KHM IDN LAO MYS MMR PHL SGP THA VNM TLS',
 CARICOM='ATG BHS BRB BLZ DMA GRD GUY HTI JAM KNA LCA VCT SUR TTO',
 PIF='AUS FJI KIR MHL FSM NRU NZL PLW PNG WSM SLB TON TUV VUT',
 MERCOSUR='ARG BRA PRY URY BOL',
 ANDEAN='BOL COL ECU PER',
 SICA='BLZ CRI DOM SLV GTM HND NIC PAN',
 ECOWAS='BEN CPV CIV GMB GHA GIN GNB LBR NGA SEN SLE TGO',
 EAC='BDI COD KEN RWA SOM SSD TZA UGA',
 SADC='AGO BWA COM COD SWZ LSO MDG MWI MUS MOZ NAM SYC ZAF TZA ZMB ZWE',
 CEMAC='CMR CAF TCD COG GNQ GAB',
 EAEU='ARM BLR KAZ KGZ RUS',
 SCO='BLR CHN IND IRN KAZ KGZ PAK RUS TJK UZB',
 BRICS='BRA CHN EGY ETH IND IDN IRN RUS ZAF ARE',
 FVEY='AUS CAN NZL GBR USA',
 NORDIC='DNK FIN ISL NOR SWE',
 TURKIC='AZE KAZ KGZ TUR UZB',
 CPLP='AGO BRA CPV GNB GNQ MOZ PRT STP TLS',
 COMMONWEALTH='ATG AUS BHS BGD BRB BLZ BWA BRN CMR CAN CYP DMA SWZ FJI GAB GMB GHA GRD GUY IND JAM KEN KIR LSO MWI MYS MDV MLT MUS MOZ NAM NRU NZL NGA PAK PNG RWA KNA LCA VCT WSM SYC SLE SGP SLB ZAF LKA TZA TGO TON TTO TUV UGA GBR VUT ZMB',
 SAARC='AFG BGD BTN IND MDV NPL PAK LKA',
)
for g, ids in G.items():
    for i in ids.split():
        assert i in nations, (g, i)
        nations[i]['groups'].append(g)

# Coarse alignment, -1..1. Stands in for UN voting similarity until that dataset is wired in.
W = {}
for i, n in nations.items():
    c = ne[i][0]['CONTINENT']; g = n['groups']
    w = {'Africa':-.1,'Asia':-.1,'Europe':.6,'North America':.3,'South America':.2,'Oceania':.55}.get(c, 0)
    if 'NATO' in g or 'EU' in g: w = .9
    if 'CSTO' in g: w = -.7
    if 'Sahel' in g: w = -.75
    if 'GCC' in g: w = .3
    W[i] = w
W.update(dict(USA=.85,GBR=.95,CAN=.95,AUS=.95,NZL=.9,JPN=.9,KOR=.85,TWN=.85,UKR=.9,ISR=.6,RUS=-1,CHN=-.85,PRK=-1,IRN=-1,BLR=-1,
 CUB=-.9,NIC=-.8,VEN=-.2,BOL=.1,BRA=.1,COL=.4,CHL=.5,ARG=.6,PRY=.5,HUN=.55,SVK=.6,TUR=.5,SRB=-.2,BIH=.4,XKX=.9,ALB=.9,MNE=.9,MKD=.9,
 MDA=.6,GEO=.0,ARM=.25,AZE=-.1,KAZ=-.35,KGZ=-.6,TJK=-.6,TKM=-.2,UZB=-.2,IND=.1,PAK=-.1,BGD=.0,LKA=.0,NPL=.0,BTN=.15,MDV=-.05,AFG=-.5,
 MMR=-.7,LAO=-.6,KHM=-.5,VNM=.05,THA=.3,PHL=.8,SGP=.45,MYS=.05,IDN=.0,BRN=.1,TLS=.2,MNG=.15,JOR=.5,IRQ=.0,SYR=.05,LBN=.15,YEM=-.1,PSE=-.3,
 EGY=.1,MAR=.5,DZA=-.4,TUN=.1,LBY=.0,SDN=-.35,ERI=-.75,ETH=-.05,KEN=.35,ZAF=-.25,ZWE=-.5,NAM=-.2,AGO=.0,GHA=.3,NGA=.15,SEN=.2,CAF=-.5,GNQ=-.35,
 LBR=.4,RWA=.1,CHE=.75,AND=.8,LIE=.8,MCO=.8,SMR=.7,VAT=.35,IRL=.8,AUT=.8,MLT=.7,CYP=.8,FSM=.7,MHL=.75,PLW=.8,NRU=.4,SLB=.0,KIR=.1,VUT=.2,BLZ=.5,CRI=.6,PAN=.5))

TRAITS = {
 'USA':('Everywhere at once','Starts with bases on five continents. Each costs Will to keep if the host cools.',dict(basing_will=1)),
 'CHN':('Shipyard of the world','Rebuilds ships at twice the normal rate. Breaking its no-first-use promise costs double trust.',dict(ship_rebuild_x=2.0,nfu=1)),
 'RUS':('Strategic depth','Damaged bases repair twice as fast and at half the price.',dict(repair_speed_x=2.0,repair_cost_x=0.5)),
 'AUS':('Long warning','Far from everyone. Launch warnings start 15 points more certain.',dict(launch_conf=15)),
 'BRA':('Good neighbour','Kindness inside its own region counts for half as much again.',dict(region_trust_x=1.5)),
 'CAN':('Polar watch','Radar reaches half as far again.',dict(radar_x=1.5)),
 'EGY':('The canal','Collects a toll of 8 Budget a day while Suez is open.',dict(extra_income=8)),
 'FRA':('Decides alone','May refuse a treaty call without spending Will.',dict(refuse_free=1)),
 'DEU':('Workshop','Repairs cost half as much.',dict(repair_cost_x=0.5)),
 'IND':("Everyone's guest",'Can be Friend to two rival blocs with no penalty.',dict(no_side_penalty=1)),
 'IDN':('Seventeen thousand islands','Its ships and submarines are heard at 70% of the usual range.',dict(noise_x=0.7)),
 'IRN':('The narrow strait','Blockades cost no Will.',dict(blockade_free=1)),
 'ISR':('Never confirmed','Rivals see a range for its arsenal, never a number. Starts with half again as many interceptors.',dict(nukes_hidden=1,interceptors_x=1.5)),
 'ITA':('Middle of the sea','Port leases cost half as much.',dict(lease_cost_x=0.5)),
 'JPN':('Quiet boats','Its submarines are heard at 60% of the usual range.',dict(sub_noise_x=0.6)),
 'PRK':('Black box','Alert level is hidden from everyone.',dict(alert_hidden=1)),
 'PAK':('Go-between','Ceasefires it brokers last twice as long.',dict(truce_x=2.0)),
 'POL':('Front door','Fighters rearm in half the time.',dict(rearm_x=0.5)),
 'SAU':('Deep pockets','Aid buys half as much trust again.',dict(aid_x=1.5)),
 'KOR':('Always ready','A scatter order saves every unit, not most of them.',dict(scatter_full=1)),
 'ESP':('Two seas','Friendships outside its own region grow half as fast again.',dict(distant_trust_x=1.5)),
 'TWN':('Indispensable','Whoever strikes it loses double the trust, everywhere.',dict(attack_trust_x=2.0)),
 'TUR':('Two keys','Sits in two alliances. Both bid for its loyalty every match.',dict(loyalty_bids=1)),
 'UKR':('Battle-tested','Its interceptors hit 70% of the time instead of 60%.',dict(intercept_p=0.7)),
 'GBR':('One boat always out','Its weapons are all at sea. One submarine is always hidden and never sharpens past a Track.',dict(hidden_sub=1)),
 'ISL':('The gate','Sees any submarine crossing between Greenland and Britain.',dict(gate=1)),
 'CHE':('Neutral ground','Hosts hotline calls. Nobody can lie about troop positions on Swiss lines.',dict(no_lies=1,broker_bonus=15)),
 'TUV':('One of everything','Five units, one vote, and nobody ever suspects it.',dict(never_suspected=1)),
 'MNG':('Third neighbour','Friendships with distant countries grow twice as fast.',dict(distant_trust_x=2.0)),
 'NOR':('Listening coast','Its sonar lines hear half as far again.',dict(sonar_x=1.5)),
 'SGP':('The strait','Collects a toll of 6 Budget a day while the strait is open.',dict(extra_income=6)),
 'PAN':('The locks','Collects a toll of 6 Budget a day while the canal is open.',dict(extra_income=6)),
 'QAT':('The back room','Ceasefires it brokers are 20 points more likely to be accepted.',dict(broker_bonus=20)),
 'DJI':('Landlord','Can rent the same port to two rivals. Neither finds out from the other.',dict(double_lease_safe=1)),
 'VAT':('Moral weight','A public apology is free, and its UN motions carry 15 extra votes.',dict(apology_free=1,vote_swing=15)),
 'OMN':('Quiet channel','Rivals weigh its offers as if it were Neutral.',dict(quiet_channel=1)),
 'NZL':('Clean hands','Fallout from other people\'s weapons never touches its friendships.',dict(fallout_immune=1)),
 'IRL':('Blue helmets','Ceasefires it brokers last half as long again.',dict(truce_x=1.5)),
 'ETH':('Seat of the union','Kindness inside its own region counts double.',dict(region_trust_x=2.0)),
 'FIN':('Shelters for everyone','A scatter order saves every unit, not most of them.',dict(scatter_full=1)),
}

BLURB = {
 'USA':'The most of everything, and the most to lose. Every friend you have is somebody else\'s target.',
 'CHN':'One treaty ally, a huge fleet and a long list of neighbours who are watching it.',
 'RUS':'The largest arsenal on Earth and the shortest list of friends.',
 'GBR':'A mid-sized fleet, a hidden submarine and friends on every ocean. Keep them.',
 'FRA':'You answer to nobody. That is a strength until you need somebody.',
 'ISL':'Six units and one of the most valuable ports on Earth. Three large countries want it.',
 'MNG':'Two giant neighbours and nowhere to hide. You win by being useful to both of them.',
 'TUV':'Five units, nine islands and one vote that counts the same as China\'s.',
 'NOR':'A short border with Russia and a long coast full of microphones.',
 'TUR':'Two alliances, two sets of promises, one strait.',
 'IND':'Everybody wants you on their side. You have borders with the two who do not.',
 'PAK':'One enemy you were born with, one you made, and two new allies.',
 'ISR':'Surrounded by history. Nobody knows quite what you have, and that is the point.',
 'PRK':'Two allies, four packages and a closed door.',
 'IRN':'Under a pause, not a peace. The strait is your best card.',
 'UKR':'A war under a ceasefire that can fail. Hold the friends who hold the line.',
 'TWN':'The most expensive neighbourhood in the world, and no treaty in writing.',
 'JPN':'One treaty, quiet submarines and three nuclear neighbours.',
 'KOR':'The most watched border on the planet is an hour from your capital.',
 'DEU':'You host weapons you do not own and allies who do not always agree.',
 'CHE':'Everyone\'s phone calls go through you. Do not pick a side out loud.',
 'VAT':'No army worth the name, one vote, and a voice that carries.',
 'DJI':'Five foreign navies already rent your harbour. Try to keep them from meeting.',
 'CUB':'Ninety miles from the country that is blockading you.',
 'AFG':'Your navy is in India, and the shortest way there is through somebody who bombed you yesterday.',
}

# ---------------------------------------------------------------- hand-placed bases: kind name lat lon
HB = {
 'USA':'P Norfolk 36.95 -76.33|P San Diego 32.69 -117.24|P Pearl Harbor 21.35 -157.97|P Bangor 47.74 -122.73|A Barksdale 32.50 -93.66|A Whiteman 38.73 -93.55|A Elmendorf 61.25 -149.81|A Langley 37.08 -76.36|S Minot 48.42 -101.36|S Malmstrom 47.51 -111.18|R Clear 64.30 -149.19|R Cape Cod 41.75 -70.54|R Beale 39.14 -121.35',
 'RUS':'P Severomorsk 69.07 33.42|P Vladivostok 43.11 131.90|P Petropavlovsk 53.02 158.65|P Baltiysk 54.65 19.91|A Engels 51.48 46.21|A Olenya 68.15 33.46|A Ukrainka 51.17 128.45|A Khotilovo 57.65 34.10|S Tatishchevo 51.67 45.57|S Uzhur 55.31 89.83|R Olenegorsk 68.11 33.91|R Lekhtusi 60.28 30.55|R Zeya 53.74 127.23',
 'CHN':'P Qingdao 36.07 120.38|P Ningbo 29.87 121.72|P Yulin 18.23 109.69|A Wuhan 30.60 114.25|A Xian 34.45 108.75|A Suixi 21.39 110.20|A Dalian 38.97 121.54|S Hami 42.28 92.50|S Yumen 40.10 96.60|R Harbin 46.53 130.76|R Hangzhou 30.29 119.13|R Hainan 19.90 109.60',
 'GBR':'P Faslane 56.07 -4.82|P Portsmouth 50.80 -1.11|A Lossiemouth 57.71 -3.34|A Coningsby 53.09 -0.17|R Shetland 60.83 -0.83|S Marham 52.65 0.55',
 'FRA':'P Brest 48.38 -4.50|P Toulon 43.10 5.92|A Istres 43.52 4.92|A Mont-de-Marsan 43.91 -0.51|S Saint-Dizier 48.64 4.90|R Lyon 45.83 4.94',
 'DEU':'P Kiel 54.35 10.15|P Wilhelmshaven 53.52 8.15|A Buchel 50.17 7.06|A Laage 53.92 12.28|S Todendorf 54.10 10.30|R Schonewalde 51.80 13.10',
 'IND':'P Mumbai 18.92 72.84|P Visakhapatnam 17.69 83.28|A Agra 27.16 77.96|A Thanjavur 10.72 79.10|S Rajasthan 26.90 72.00|R Kerala 9.90 76.40',
 'PAK':'P Karachi 24.80 66.97|P Ormara 25.21 64.64|A Sargodha 32.05 72.67|A Shahbaz 28.28 68.45|S Khuzdar 27.80 66.60|R Kallar Kahar 32.80 72.70',
 'ISR':'P Haifa 32.82 35.00|P Ashdod 31.82 34.65|A Nevatim 31.21 35.01|A Ramat David 32.66 35.18|S Sdot Micha 31.74 34.92|R Mount Keren 30.95 34.60',
 'PRK':'P Sinpo 40.02 128.17|P Nampo 38.72 125.40|A Wonsan 39.17 127.49|A Uiju 40.03 124.53|S Hoejung 41.35 126.90|R Hwangju 38.65 125.79',
 'JPN':'P Yokosuka 35.29 139.67|P Sasebo 33.16 129.72|A Misawa 40.70 141.37|A Naha 26.20 127.65|S Kyushu 32.70 131.00|R Shimokoshiki 31.64 129.71',
 'KOR':'P Busan 35.10 129.10|P Donghae 37.50 129.14|A Osan 37.09 127.03|A Daegu 35.89 128.66|S Chungju 37.03 127.88|R Jeju 33.40 126.50',
 'TWN':'P Kaohsiung 22.61 120.28|P Keelung 25.15 121.75|A Hualien 24.02 121.62|A Tainan 22.95 120.21|S Taoyuan 24.90 121.20|R Leshan 24.50 121.05',
 'AUS':'P Fremantle 32.23S 115.68|P Sydney 33.86S 151.23|A Darwin 12.41S 130.88|A Amberley 27.64S 152.71|S Woomera 31.15S 136.80|R Laverton 28.33S 122.01',
 'CAN':'P Halifax 44.66 -63.59|P Esquimalt 48.43 -123.42|A Cold Lake 54.41 -110.28|A Bagotville 48.33 -70.99|S Shilo 49.80 -99.60|R Alert 82.50 -62.35',
 'BRA':'P Rio de Janeiro 22.88S -43.17|P Itaguai 22.93S -43.84|P Belem 1.45S -48.50|A Anapolis 16.23S -48.96|A Natal 5.91S -35.25|S Formosa 15.55S -47.30|R Boa Vista 2.84 -60.69',
 'ITA':'P Taranto 40.45 17.20|P La Spezia 44.10 9.83|A Aviano 46.03 12.60|A Trapani 37.91 12.49|S Pisa 43.68 10.39|R Lampedusa 35.50 12.60',
 'ESP':'P Rota 36.62 -6.35|P Cartagena 37.59 -0.98|A Moron 37.17 -5.62|A Zaragoza 41.67 -1.04|S Albacete 38.95 -1.86|R Gran Canaria 28.02 -15.60',
 'POL':'P Gdynia 54.53 18.55|P Swinoujscie 53.91 14.26|A Malbork 54.03 19.13|A Lask 51.55 19.18|S Morag 53.92 19.93|R Labunie 50.65 23.35',
 'TUR':'P Golcuk 40.72 29.80|P Aksaz 36.84 28.39|A Incirlik 37.00 35.43|A Konya 37.98 32.58|S Kirklareli 41.73 27.22|R Kurecik 38.35 37.79',
 'UKR':'P Odesa 46.49 30.74|P Izmail 45.35 28.84|A Starokostiantyniv 49.74 27.26|A Myrhorod 49.93 33.64|S Uman 48.75 30.22|R Lviv 49.80 23.95',
 'SAU':'P Jubail 27.04 49.64|P Jeddah 21.47 39.15|A Dhahran 26.27 50.15|A Khamis Mushait 18.30 42.80|S Al-Watah 24.10 44.90|R Tabuk 28.37 36.62',
 'EGY':'P Alexandria 31.18 29.87|P Berenice 23.95 35.48|A Cairo West 30.12 30.92|A Luxor 25.67 32.71|S Dahshur 29.80 31.10|R Hurghada 27.18 33.80',
 'IRN':'P Bandar Abbas 27.15 56.21|P Chabahar 25.29 60.62|A Isfahan 32.62 51.70|A Tabriz 38.13 46.24|S Khorramabad 33.49 48.36|R Bushehr 28.95 50.83',
 'IDN':'P Surabaya 7.20S 112.73|P Jakarta 6.10S 106.88|A Makassar 5.06S 119.55|A Pekanbaru 0.46 101.44|S Bandung 6.95S 107.60|R Natuna 3.91 108.39',
 'ISL':'P Reykjavik 64.15 -21.94|A Keflavik 63.98 -22.61|R Stokksnes 64.24 -14.96',
 'NOR':'P Bergen 60.39 5.23|A Andoya 69.29 16.14|R Vardo 70.37 31.13|S Orland 63.70 9.60',
 'DNK':'P Frederikshavn 57.44 10.55|A Pituffik 76.53 -68.70|R Bornholm 55.06 14.91',
 'SWE':'P Karlskrona 56.16 15.59|A Lulea 65.54 22.12|R Gotland 57.66 18.35',
 'FIN':'P Turku 60.43 22.22|A Rovaniemi 66.56 25.83|R Kuopio 63.01 27.80',
 'DJI':'P Djibouti 11.60 43.14|A Ambouli 11.55 43.16|R Obock 11.97 43.29',
 'BHR':'P Manama 26.21 50.61|A Isa 25.92 50.59|R Muharraq 26.27 50.63',
 'SGP':'P Changi 1.32 104.03|A Paya Lebar 1.36 103.91|R Bukit Timah 1.35 103.78',
 'CUB':'P Mariel 23.02 -82.75|A San Antonio 22.87 -82.51|R Holguin 20.79 -76.31',
 'PHL':'P Subic Bay 14.81 120.28|A Clark 15.19 120.56|R Palawan 9.74 118.76',
 'VNM':'P Cam Ranh 11.90 109.22|A Da Nang 16.04 108.20|R Hai Phong 20.82 106.72',
 'SYR':'P Latakia 35.52 35.77|A Palmyra 34.56 38.32|R Aleppo 36.18 37.22',
 'GRC':'P Souda Bay 35.49 24.14|A Larissa 39.65 22.46|R Limnos 39.92 25.24',
 'PRT':'P Lisbon 38.69 -9.18|A Beja 38.08 -7.93|R Azores 38.76 -27.09',
 'CYP':'P Limassol 34.65 33.02|A Paphos 34.72 32.48|R Larnaca 34.87 33.62',
 'QAT':'P Umm Al Houl 25.10 51.62|A Al Udeid 25.12 51.31|R Doha 25.27 51.56',
 'OMN':'P Duqm 19.67 57.71|A Thumrait 17.67 54.02|R Musandam 26.17 56.24',
 'ARE':'P Jebel Ali 25.02 55.05|A Al Dhafra 24.25 54.55|R Fujairah 25.12 56.33',
 'ROU':'P Constanta 44.17 28.65|A Mihail Kogalniceanu 44.36 28.49|R Deveselu 43.78 24.38',
 'BLR':'A Baranovichi 53.10 26.05|R Gantsevichi 52.86 26.48',
 'KAZ':'A Karaganda 49.67 73.33|R Balkhash 46.60 74.53',
 'MNG':'A Ulaanbaatar 47.84 106.77|R Erdenet 49.03 104.08',
 'COD':'P Banana 6.01S 12.40',
 'IRQ':'P Umm Qasr 30.03 47.95',
 'KHM':'P Sihanoukville 10.64 103.50',
 'SVN':'P Koper 45.55 13.73',
 'LKA':'P Hambantota 6.12 81.10|A Katunayake 7.18 79.88|R Trincomalee 8.54 81.18',
 'SOM':'P Mogadishu 2.03 45.34|A Mogadishu 2.01 45.30|R Bosaso 11.28 49.15',
}
CITY = {  # cities to use where Natural Earth's list would be wrong or needlessly provocative
 'ISR':['Tel Aviv-Yafo','Haifa','Beersheba','Netanya','Ashqelon'],
 'PSE':['Gaza','Ramallah'],
 'SAU':['Riyadh','Jeddah','Dammam','Tabuk','Buraydah'],
}
CITY_XY = {'Ramallah':(31.90,35.20,150000),'Beersheba':(31.25,34.79,210000),'Netanya':(32.33,34.86,220000),'Ashqelon':(31.67,34.57,140000)}

places = rd('ne_10m_populated_places')
pp = {}
for rec, shp in places:
    a = NE_FIX.get(rec['ADM0_A3'], rec['ADM0_A3'])
    if rec['SCALERANK'] > 10: continue
    pp.setdefault(a, []).append((rec['NAME'], round(rec['LATITUDE'],3), round(rec['LONGITUDE'],3), int(rec['POP_MAX']), int(rec['ADM0CAP'] or 0) and rec['FEATURECLA'].startswith('Admin-0 capital')))
NCITY = {1:8, 2:5, 3:3, 4:2, 5:1}
ports = [(r['name'], s.points[0][1], s.points[0][0], r['scalerank']) for r, s in rd('ne_10m_ports')]
airports = [(r['name'], s.points[0][1], s.points[0][0], r['scalerank'], r['type']) for r, s in rd('ne_10m_airports')]

ids_ = [i for i in ne if i in nations]
tree = STRtree([ne[i][1] for i in ids_])
port_of = {}
for p in ports:
    pt = Point(p[2], p[1]); k = int(tree.nearest(pt))
    if ne[ids_[k]][1].distance(pt) < .3: port_of.setdefault(ids_[k], []).append(p)

def h(*a): return zlib.crc32('|'.join(map(str, a)).encode())
def clean(s): return re.sub(r"\s*(Int'l|International|Airport|\(.*?\))", '', s).strip().rstrip('.')
def num(s): return -float(s[:-1]) if s.endswith('S') else float(s)
def km(a, b, c, d):
    p = math.pi/180
    x = math.sin((c-a)*p/2)**2 + math.cos(a*p)*math.cos(c*p)*math.sin((d-b)*p/2)**2
    return 12742*math.asin(math.sqrt(x))

out_n, out_b = [], []
KIND = {'P':'port','A':'air','R':'radar','S':'silo'}
for i, n in sorted(nations.items(), key=lambda kv: (kv[1]['tier'], kv[1]['name'])):
    rec, geo = ne[i]
    lx, ly = float(rec['LABEL_X']), float(rec['LABEL_Y'])
    lst_ = sorted(pp.get(i, []), key=lambda p: (-p[4], -p[3]))
    if i in CITY:
        d = {p[0]: p for p in lst_}
        lst_ = [d.get(c) or (c, *CITY_XY[c], False) for c in CITY[i] if c in d or c in CITY_XY]
    seen, cities = [], []
    for p in lst_:
        if any(km(p[1], p[2], q['lat'], q['lon']) < 40 for q in cities) or p[3] < 1: continue
        cities.append(dict(name={'Shenyeng':'Shenyang'}.get(p[0],p[0]), lat=p[1], lon=p[2], pop=p[3]))
        if len(cities) == NCITY[n['tier']]: break
    if not cities:
        cities = [dict(name=n['name'], lat=round(ly,3), lon=round(lx,3), pop=max(500, int(rec['POP_EST'])))]
    cap = cities[0]
    bases = []
    hand = HB.get(i)
    if hand:
        for e in hand.split('|'):
            k, *nm, la, lo = e.split(' ')
            bases.append((KIND[k], ' '.join(nm), num(la), float(lo)))
    have = {b[0] for b in bases}
    buf = geo.buffer(0.15)
    if 'port' not in have and not n['navy_host']:
        c = port_of.get(i, [])
        main = max((g for g in getattr(geo, 'geoms', [geo])), key=lambda g: g.area)
        if c:
            c.sort(key=lambda p: (p[3], km(p[1], p[2], cap['lat'], cap['lon'])))
            p = c[0]; bases.append(('port', p[0], p[1], p[2]))
        else:
            q = nearest_points(main.exterior, Point(cap['lon'], cap['lat']))[0]
            bases.append(('port', cap['name'], q.y, q.x))
    if 'air' not in have:
        c = [a for a in airports if buf.contains(Point(a[2], a[1]))]
        c.sort(key=lambda a: ('mil' not in a[4], a[3], km(a[1], a[2], cap['lat'], cap['lon'])))
        if c: bases.append(('air', clean(c[0][0]), c[0][1], c[0][2]))
        else: bases.append(('air', cap['name'], cap['lat']+.02, cap['lon']+.02))
    if 'radar' not in have:
        # the point of the main landmass farthest from the airfield: most useful horizon
        main = max((g for g in getattr(geo, 'geoms', [geo])), key=lambda g: g.area)
        a = [b for b in bases if b[0] == 'air'][0]
        pts = list(main.exterior.coords)[::max(1, len(main.exterior.coords)//60)]
        q = max(pts, key=lambda p: km(p[1], p[0], a[2], a[3]) - .3*km(p[1], p[0], ly, lx))
        c = main.centroid; f = .88
        bases.append(('radar', f"{n['name']} radar", q[1]*f+c.y*(1-f), q[0]*f+c.x*(1-f)))
    if 'silo' not in have:
        p = geo.representative_point()
        a = [b for b in bases if b[0] == 'air'][0]
        sx, sy = (p.x*2+a[3])/3, (p.y*2+a[2])/3
        if not geo.contains(Point(sx, sy)): sx, sy = p.x, p.y
        bases.append(('silo', f"{n['name']} batteries", sy, sx))
    order = {'port':0,'air':1,'radar':2,'silo':3}
    bases.sort(key=lambda b: order[b[0]])
    for b in bases:
        out_b.append(dict(nation=i, kind=b[0], name=b[1], lat=round(b[2],3), lon=round(b[3],3)))
        if not buf.contains(Point(b[3], b[2])) and hand: print('  outside', i, b)
    t = TRAITS.get(i)
    e = dict(id=i, name=n['name'], tier=n['tier'], region=rec['SUBREGION'], label=[round(ly,2), round(lx,2)], align=round(W[i],2),
             forces=n['forces'])
    if n['nukes']: e['nukes'] = n['nukes']
    if n['navy_host']: e['navy_host'] = n['navy_host']
    e['groups'] = sorted(set(g.replace('Five Powers','FIVE_POWERS').replace('Sahel','SAHEL').replace('Makkah','MAKKAH') for g in n['groups'] if g in ('NATO','EU','AUKUS','Five Powers','GCC','Makkah','CSTO','Sahel') or g.isupper()))
    if t: e['trait'] = dict(name=t[0], effect=t[1], mods=t[2])
    if i in BLURB: e['blurb'] = BLURB[i]
    e['cities'] = cities
    out_n.append(e)

class D(yaml.SafeDumper): pass
D.add_representer(dict, lambda d, v: d.represent_mapping('tag:yaml.org,2002:map', v.items(), flow_style=set(v) <= {'name','lat','lon','pop','nation','kind','missiles','ships','subs','fighters','bombers'} or all(isinstance(x,(int,float)) for x in v.values())))
D.add_representer(list, lambda d, v: d.represent_sequence('tag:yaml.org,2002:seq', v, flow_style=all(not isinstance(x, dict) for x in v)))
def dump(p, o, head): p.write_text(head + yaml.dump(o, Dumper=D, sort_keys=False, allow_unicode=True, width=250))
OUT.mkdir(parents=True, exist_ok=True)
dump(OUT/'nations.yaml', dict(nations=out_n), '# Nation roster, December 2026 pack. Force counts are game values, not estimates of real forces.\n# Cities and label points: Natural Earth (public domain).\n')
dump(OUT/'bases.yaml', dict(bases=out_b), '# Bases. Major powers are placed by hand from public place names, the rest are derived from Natural Earth ports and airports.\n# Kinds: port, air, radar, silo. Positions are approximate on purpose.\n')
print('bases', len(out_b), 'cities', sum(len(e['cities']) for e in out_n))
