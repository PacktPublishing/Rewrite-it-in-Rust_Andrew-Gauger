"""The Cairn sensor board, rev A: every part, its footprint, and its nets.

One source of truth. gen_sch.py turns it into a KiCad schematic and
gen_pcb.py into a placed board. Pin numbers are the KiCad symbol's, which
match the footprint pads (checked against each part's datasheet: see
README.md, "Sources").

Each part: ref -> (lib_id, value, footprint, {pin: net}, (x_mm, y_mm, rot)).
Pins not listed are left unconnected (and flagged no-connect).
"""

R0402 = "Resistor_SMD:R_0402_1005Metric"
C0402 = "Capacitor_SMD:C_0402_1005Metric"
C0603 = "Capacitor_SMD:C_0603_1608Metric"
C1210 = "Capacitor_SMD:C_1210_3225Metric"

PARTS = {}
PLACE = {}


def part(ref, lib_id, value, fp, nets, at=None):
    PARTS[ref] = (lib_id, value, fp, {str(k): v for k, v in nets.items()})
    if at:
        PLACE[ref] = at


def R(ref, value, a, b, at=None):
    part(ref, "Device:R", value, R0402, {1: a, 2: b}, at)


def C(ref, value, a, b="GND", fp=C0402, at=None):
    part(ref, "Device:C", value, fp, {1: a, 2: b}, at)


# --- The MCU: STM32L476RG, same LQFP64 pin functions as the bench F446 ---
part("U1", "MCU_ST_STM32L4:STM32L476RGTx", "STM32L476RGT6",
     "Package_QFP:LQFP-64_10x10mm_P0.5mm", {
         1: "3V0",            # VBAT pin: no backup cell, tie to VDD
         3: "LSE_IN", 4: "LSE_OUT",
         7: "NRST",
         8: "MODEM_STATUS", 9: "GNSS_PPS", 10: "MODEM_PSM",
         12: "GND", 13: "3V0",
         14: "UART4_TX",       # PA0 -> GNSS RXD
         15: "UART4_RX",       # PA1 <- GNSS TXD
         16: "UART2_TX",       # PA2 -> modem RXD (through U7)
         17: "UART2_RX",       # PA3 <- modem TXD (through U7)
         18: "GND", 19: "3V0",
         20: "VCELL_SENSE",    # PA4, ADC
         26: "GNSS_EN", 27: "MODEM_PWRKEY_CTL", 28: "MODEM_RESET_CTL",
         31: "GND", 32: "3V0",
         41: "ACC_INT1", 42: "ACC_INT2",   # PA8, PA9: as on the bench
         46: "SWDIO", 47: "GND", 48: "3V0", 49: "SWCLK",
         55: "SWO", 60: "BOOT0",
         61: "I2C_SCL", 62: "I2C_SDA",     # PB8, PB9: as on the bench
         63: "GND", 64: "3V0",
     }, (152, 128, 0))

# --- The radio: Quectel BG95-M3, LTE-M/NB-IoT. Its own GNSS is unused:
# it time-shares with LTE, and V1's nmea.c wants a UART of NMEA. ---
BG95_GND = [3, 31, 48, 50, 54, 55, 58, 59, 61, 62, 67, 68, 69, 70, 71, 72,
            73, 74, 79, 80, 81, 82, 89, 90, 91, 100, 101, 102]
bg95 = {p: "GND" for p in BG95_GND}
bg95.update({
    32: "VCELL", 33: "VCELL", 52: "VCELL", 53: "VCELL",
    29: "1V8_MODEM",          # VDD_EXT: the modem's 1.8 V I/O rail
    34: "MODEM_RXD", 35: "MODEM_TXD",
    20: "MODEM_STATUS_1V8", 1: "MODEM_PSM_1V8",
    15: "MODEM_PWRKEY", 17: "MODEM_RESET_N",
    43: "USIM_VDD", 44: "USIM_RST", 45: "USIM_DATA", 46: "USIM_CLK",
    47: "GND",
    60: "ANT_LTE",
})
part("U2", "RF_GSM:BG95-M3", "BG95-M3", "RF_GSM:Quectel_BG95", bg95,
     (117, 134, 0))

# --- GNSS: u-blox MAX-M10S on UART4, switched off between fixes ---
part("U3", "RF_GPS:MAX-M10S", "MAX-M10S", "RF_GPS:ublox_MAX", {
    1: "GND", 10: "GND", 12: "GND",
    2: "UART4_RX", 3: "UART4_TX", 4: "GNSS_PPS",
    6: "GNSS_VCC",            # V_BCKP: 32 uA in backup, so switched too
    7: "GNSS_VCC", 8: "GNSS_VCC",   # V_IO must equal VCC (2.7-3.6 V)
    11: "ANT_GNSS",
    15: "GND",                # VIO_SEL (u-blox migration notes)
}, (163, 110, 0))

# --- Sensors on I2C1 ---
part("U4", "cairn:IIS2DLPC", "IIS2DLPC", "Package_LGA:LGA-12_2x2mm_P0.5mm", {
    1: "I2C_SCL", 4: "I2C_SDA",
    2: "3V0",                 # CS high: I2C
    3: "3V0",                 # SA0 high: 0x19, and no pull-up current
    5: "GND", 6: "GND", 7: "GND", 8: "GND",
    9: "3V0", 10: "3V0",
    11: "ACC_INT2", 12: "ACC_INT1",
}, (166, 128, 0))
part("U5", "Sensor_Humidity:SHT4x", "SHT40-AD1B",
     "Sensor_Humidity:Sensirion_DFN-4_1.5x1.5mm_P0.8mm_SHT4x_NoCentralPad", {
         1: "I2C_SDA", 2: "I2C_SCL", 3: "3V0", 4: "GND",
     }, (171.5, 128, 0))

# --- Power ---
part("U6", "cairn:TPS7A0230", "TPS7A0230PDBVR", "Package_TO_SOT_SMD:SOT-23-5", {
    1: "VCELL", 2: "GND", 3: "VCELL", 5: "3V0",
}, (133, 108, 0))
part("U8", "Power_Management:TPS22917DBV", "TPS22917DBVR",
     "Package_TO_SOT_SMD:SOT-23-6", {
         1: "3V0", 2: "GND", 3: "GNSS_EN", 5: "GNSS_VCC", 6: "GNSS_VCC",
     }, (154, 108, 0))
part("U7", "Logic_LevelTranslator:TXB0104PW", "TXB0104PWR",
     "Package_SO:TSSOP-14_4.4x5mm_P0.65mm", {
         1: "1V8_MODEM", 8: "1V8_MODEM", 7: "GND", 14: "3V0",
         2: "MODEM_RXD", 13: "UART2_TX",
         3: "MODEM_TXD", 12: "UART2_RX",
         4: "MODEM_STATUS_1V8", 11: "MODEM_STATUS",
         5: "MODEM_PSM_1V8", 10: "MODEM_PSM",
     }, (134, 133, 0))
part("Q1", "Transistor_FET:2N7002", "2N7002", "Package_TO_SOT_SMD:SOT-23",
     {1: "MODEM_PWRKEY_CTL", 2: "GND", 3: "MODEM_PWRKEY"}, (110, 150.5, 0))
part("Q2", "Transistor_FET:2N7002", "2N7002", "Package_TO_SOT_SMD:SOT-23",
     {1: "MODEM_RESET_CTL", 2: "GND", 3: "MODEM_RESET_N"}, (115, 150.5, 0))
part("Y1", "Device:Crystal", "32.768 kHz 6 pF", "Crystal:Crystal_SMD_3215-2Pin_3.2x1.5mm",
     {1: "LSE_IN", 2: "LSE_OUT"}, (142, 119, 0))

# --- Connectors ---
part("J1", "Connector:SIM_Card_Shielded", "nano-SIM", "Connector_Card:nanoSIM_GCT_SIM8060-6-0-14-00", {
    1: "USIM_VDD", 2: "SIM_RST", 3: "SIM_CLK", 5: "GND", 7: "SIM_DATA",
    "SH": "GND",
}, (139, 148, 0))
part("J2", "Connector:Conn_Coaxial", "U.FL LTE", "Connector_Coaxial:U.FL_Hirose_U.FL-R-SMT-1_Vertical",
     {1: "ANT_LTE", 2: "GND"}, (111.75, 116.5, 0))
part("J3", "Connector:Conn_Coaxial", "U.FL GNSS", "Connector_Coaxial:U.FL_Hirose_U.FL-R-SMT-1_Vertical",
     {1: "ANT_GNSS", 2: "GND"}, (171.5, 117, 0))
part("J4", "Connector_Generic:Conn_01x02", "Li-SOCl2 cell", "Connector_JST:JST_PH_B2B-PH-K_1x02_P2.00mm_Vertical",
     {1: "VCELL", 2: "GND"}, (104.5, 112, 90))
part("J5", "Connector:Conn_ARM_SWD_TagConnect_TC2030-NL", "SWD",
     "Connector:Tag-Connect_TC2030-IDC-NL_2x03_P1.27mm_Vertical", {
         1: "3V0", 2: "SWDIO", 3: "NRST", 4: "SWCLK", 5: "GND", 6: "SWO",
     }, (155, 146, 0))
for i, at in enumerate([(103.5, 103.5), (172.5, 103.5), (103.5, 152.5), (172.5, 152.5)], 1):
    part(f"H{i}", "Mechanical:MountingHole", "M3", "MountingHole:MountingHole_3.2mm_M3", {}, at + (0,))

# --- Passives ---
# The supercapacitor: two 8 mm cells in series (5.4 V), 150 mOhm ESR,
# carries the modem's transmit bursts. Footprint from the SCM datasheet.
part("C1", "Device:C_Polarized", "1 F 5.4 V", "cairn:CP_AVX_SCMR18_2x8mm_P11.5mm",
     {1: "VCELL", 2: "GND"}, (120, 109.5, 0))
C("C2", "100uF", "VCELL", fp=C1210, at=(131.5, 121, 90))     # modem bulk
C("C3", "10uF", "VCELL", fp=C0603, at=(126, 119, 0))
C("C4", "100nF", "VCELL", at=(123.5, 119, 0))
C("C5", "33pF", "VCELL", at=(121.5, 119, 0))
C("C6", "1uF", "VCELL", at=(130, 106, 90))                 # LDO in
C("C7", "1uF", "3V0", at=(136, 106, 90))                   # LDO out
C("C8", "10uF", "3V0", fp=C0603, at=(138.5, 108, 90))
C("C9", "100nF", "3V0", at=(144, 124, 90))                  # U1 VDD
C("C10", "100nF", "3V0", at=(152, 120.5, 0))
C("C11", "100nF", "3V0", at=(160, 132, 90))
C("C12", "100nF", "3V0", at=(158, 121, 90))                 # VDDUSB
C("C13", "4.7uF", "3V0", fp=C0603, at=(146, 136.5, 0))
C("C14", "100nF", "3V0", at=(144, 131, 90))                 # VDDA
C("C15", "1uF", "3V0", at=(142.5, 131, 90))
C("C16", "100nF", "3V0", at=(144, 127, 90))                 # VBAT pin
C("C17", "100nF", "NRST", at=(144, 129, 90))
C("C18", "4.3pF", "LSE_IN", at=(139.5, 117, 0))
C("C19", "4.3pF", "LSE_OUT", at=(144.5, 117, 0))
C("C20", "100nF", "3V0", at=(164.5, 125.5, 0))                # U4
C("C21", "100nF", "3V0", at=(167.5, 125.5, 0))
C("C22", "100nF", "3V0", at=(171.5, 125.5, 0))                # U5
C("C23", "100nF", "1V8_MODEM", at=(132.5, 129.3, 0))         # U7 VCCA
C("C24", "100nF", "3V0", at=(135.5, 129.3, 0))               # U7 VCCB
C("C25", "1uF", "1V8_MODEM", at=(122, 149, 0))              # VDD_EXT
C("C26", "1uF", "3V0", at=(151, 106, 90))                   # U8 in
C("C27", "1uF", "GNSS_VCC", at=(155.5, 104.2, 0))              # U8 out
C("C28", "100nF", "GNSS_VCC", at=(156, 112, 90))
C("C29", "100nF", "USIM_VDD", at=(134.5, 138.6, 0))
C("C30", "100nF", "VCELL_SENSE", at=(130, 116.5, 90))
R("R1", "4.7k", "I2C_SCL", "3V0", at=(149.5, 116.8, 90))
R("R2", "4.7k", "I2C_SDA", "3V0", at=(151, 116.8, 90))
R("R3", "10k", "BOOT0", "GND", at=(148, 120.5, 0))
R("R4", "1M", "VCELL", "VCELL_SENSE", at=(129.5, 112.5, 90))
R("R5", "1M", "VCELL_SENSE", "GND", at=(131.5, 116.5, 90))
R("R6", "100k", "MODEM_PWRKEY_CTL", "GND", at=(110, 154, 0))
R("R7", "100k", "MODEM_RESET_CTL", "GND", at=(115, 154, 0))
# No pull-down on GNSS_EN: the TPS22917's ON pin has a 750 kOhm smart pull-down.
R("R9", "22", "USIM_RST", "SIM_RST", at=(132, 126.8, 90))
R("R10", "22", "USIM_CLK", "SIM_CLK", at=(133.5, 126.8, 90))
R("R11", "22", "USIM_DATA", "SIM_DATA", at=(135, 126.8, 90))
R("R12", "10k", "USIM_DATA", "USIM_VDD", at=(136.5, 126.8, 90))

BOARD = (100, 100, 176, 156)   # x0, y0, x1, y1 in mm
NETCLASSES = {
    "Power": (["/VCELL"], 0.8),
    "RF": (["/ANT_LTE", "/ANT_GNSS"], 0.35),
}
# Footprint-only parts: no line on the bill of materials
NOBOM = {"H1", "H2", "H3", "H4", "J5"}

# --- Sourcing: manufacturer, part number, LCSC number, datasheet ---
# Every LCSC number was checked against its manufacturer part number
# (2026-12-02). Datasheets are in ../../datasheets/ (repository root) unless a URL is given.
# Passives are keyed by (value, footprint); everything else by reference.
PASSIVES = {
    ("100nF", C0402): ("Samsung", "CL05B104KO5NNNC", "C1525", "16 V X7R"),
    ("1uF", C0402): ("Samsung", "CL05A105KA5NQNC", "C52923", "25 V X5R"),
    ("33pF", C0402): ("Samsung", "CL05C330JB5NNNC", "C70465", "50 V C0G"),
    ("4.3pF", C0402): ("Murata", "GJM1555C1H4R3BB01D", "C426034", "50 V C0G"),
    ("4.7uF", C0603): ("Samsung", "CL10A475KO8NNNC", "C19666", "16 V X5R"),
    ("10uF", C0603): ("Samsung", "CL10A106KP8NNNC", "C19702", "10 V X5R"),
    ("100uF", C1210): ("Murata", "GRM32ER60J107ME20L", "C88154", "6.3 V X5R"),
    ("4.7k", R0402): ("UNI-ROYAL", "0402WGF4701TCE", "C25900", "1%"),
    ("10k", R0402): ("UNI-ROYAL", "0402WGF1002TCE", "C25744", "1%"),
    ("100k", R0402): ("UNI-ROYAL", "0402WGF1003TCE", "C25741", "1%"),
    ("1M", R0402): ("UNI-ROYAL", "0402WGF1004TCE", "C26083", "1%"),
    ("22", R0402): ("UNI-ROYAL", "0402WGF220JTCE", "C25092", "5%"),
}
PARTS_SOURCE = {
    "U1": ("STMicroelectronics", "STM32L476RGT6", "C74797", "DS10198-stm32l476rg.pdf"),
    "U2": ("Quectel", "BG95M3LA-64-SGNS", "C2960993", "BG95-quectel-hardware-design-V1.3.pdf"),
    "U3": ("u-blox", "MAX-M10S-00B", "C4153167", "MAX-M10S-datasheet-UBX-20035208.pdf"),
    "U4": ("STMicroelectronics", "IIS2DLPCTR", "C2655082", "DS12249-iis2dlpc.pdf"),
    "U5": ("Sensirion", "SHT40-AD1B-R2", "C2909890", "SHT4x-sensirion.pdf"),
    "U6": ("Texas Instruments", "TPS7A0230PDBVR", "C3747031", "TPS7A02-ti.pdf"),
    "U7": ("Texas Instruments", "TXB0104PWR", "C60708", "TXB0104-ti.pdf"),
    "U8": ("Texas Instruments", "TPS22917DBVR", "C2681320", "TPS22917-ti.pdf"),
    "Q1": ("CJ (Jiangsu Changjing)", "2N7002", "C8545", "2N7002-onsemi.pdf (same part, onsemi)"),
    "Q2": ("CJ (Jiangsu Changjing)", "2N7002", "C8545", "2N7002-onsemi.pdf (same part, onsemi)"),
    "Y1": ("NDK", "NX3215SA-32.768KHZ-EXS00A-MU00525", "C528987", "NX3215SA-ndk.pdf"),
    "J1": ("GCT", "SIM8060-6-0-14-00-A", "C6296715", "SIM8060-gct.pdf"),
    "J2": ("Hirose", "U.FL-R-SMT-1(10)", "C88373", "U.FL-hirose.pdf"),
    "J3": ("Hirose", "U.FL-R-SMT-1(10)", "C88373", "U.FL-hirose.pdf"),
    "J4": ("JST", "B2B-PH-K-S(LF)(SN)", "C131337", "PH-connector-jst.pdf"),
    "J5": ("Tag-Connect", "TC2030-IDC-NL (cable; footprint only)", "", "TC2030-IDC-NL-tag-connect.pdf"),
    "C1": ("KYOCERA AVX", "SCMR18D105MRBB0", "", "SCM-supercap-kyocera-avx.pdf"),
}


def source(ref):
    """(manufacturer, part number, LCSC number, note or datasheet)."""
    if ref in PARTS_SOURCE:
        return PARTS_SOURCE[ref]
    lib_id, value, fp, _ = PARTS[ref]
    if (value, fp) in PASSIVES:
        return PASSIVES[(value, fp)]
    return ("", "", "", "")


# Original 3D models (models.py) for footprints KiCad ships without one.
MODELS = {"U2": "BG95-M3", "U3": "MAX-M10S", "U5": "SHT40", "J1": "SIM8060",
          "C1": "SCMR18D105"}

# ERC warnings accepted on purpose: (check, (ref, pin), (ref, pin), reason).
# The first pin is the one KiCad places the marker on. gen_sch.py writes
# these into the project file, so ERC reports 0 and a new warning stands out.
ERC_ACCEPTED = [
    ("pin_to_pin", ("U8", "5"), ("U8", "6"),
     "QOD tied to VOUT: TPS22917 datasheet 9.3.3, fastest discharge through "
     "the internal 150 ohm, so the GNSS rail is fully off between fixes. "
     "The symbol calls QOD open collector."),
    ("pin_to_pin", ("U4", "3"), ("U6", "5"),
     "SA0 tied to 3.0 V (I2C address 0x19): IIS2DLPC DS12249 Table 3, the "
     "SA0 pull-up (about 26 kohm at 3.0 V) cannot be disconnected, so SA0 "
     "low would draw about 115 uA. In I2C mode (CS high) the pin is an input; "
     "the symbol calls it bidirectional for SPI."),
]
