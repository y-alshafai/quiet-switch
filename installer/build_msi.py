"""Build an offline, per-user Windows Installer package for Quiet Switch."""

import argparse
import ctypes as c
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile
import uuid

MSI = c.WinDLL("msi")
UINT, INT, PTR, TEXT = c.c_uint, c.c_int, c.c_void_p, c.c_wchar_p

def api(name, result, *signature):
    call = getattr(MSI, name)
    call.restype, call.argtypes = result, signature
    return call

open_database = api("MsiOpenDatabaseW", UINT, TEXT, PTR, c.POINTER(UINT))
open_view = api("MsiDatabaseOpenViewW", UINT, UINT, TEXT, c.POINTER(UINT))
execute = api("MsiViewExecute", UINT, UINT, UINT)
fetch = api("MsiViewFetch", UINT, UINT, c.POINTER(UINT))
close = api("MsiCloseHandle", UINT, UINT)
commit = api("MsiDatabaseCommit", UINT, UINT)
new_record = api("MsiCreateRecord", UINT, UINT)
set_string = api("MsiRecordSetStringW", UINT, UINT, UINT, TEXT)
set_stream = api("MsiRecordSetStreamW", UINT, UINT, UINT, TEXT)
set_integer = api("MsiRecordSetInteger", UINT, UINT, UINT, INT)
read_stream = api("MsiRecordReadStream", UINT, UINT, UINT, PTR, c.POINTER(UINT))
get_summary = api("MsiGetSummaryInformationW", UINT, UINT, TEXT, UINT, c.POINTER(UINT))
set_summary = api("MsiSummaryInfoSetPropertyW", UINT, UINT, UINT, UINT, INT, PTR, TEXT)
persist_summary = api("MsiSummaryInfoPersist", UINT, UINT)
verify_package = api("MsiVerifyPackageW", UINT, TEXT)
last_error = api("MsiGetLastErrorRecord", UINT)
format_record = api("MsiFormatRecordW", UINT, UINT, UINT, TEXT, c.POINTER(UINT))

def check(result, operation):
    if result:
        details = ""
        record = last_error()
        if record:
            text = c.create_unicode_buffer(2048)
            size = UINT(len(text))
            if not format_record(0, record, text, c.byref(size)):
                details = ": " + text.value
            close(record)
        raise RuntimeError(f"{operation} failed ({result}){details}")

class Database:
    def __init__(self, path, mode):
        self.handle = UINT()
        check(open_database(str(path), mode, c.byref(self.handle)), "Open MSI")

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        close(self.handle)

    def sql(self, query, values=()):
        view = UINT()
        check(open_view(self.handle, query, c.byref(view)), query)
        record = new_record(len(values)) if values else 0
        try:
            for i, value in enumerate(values, 1):
                if value is None:
                    continue
                setter = set_integer if isinstance(value, int) else set_stream if isinstance(value, Path) else set_string
                check(setter(record, i, str(value) if isinstance(value, Path) else value), "Populate field")
            check(execute(view, record), query)
        finally:
            if record:
                close(record)
            close(view)

    def table(self, name, columns, key, rows):
        names = [col.split()[0] for col in columns]
        definitions = ", ".join(f"{quote(col.split()[0])} {col.split(' ',1)[1]}" for col in columns)
        self.sql(f"CREATE TABLE {quote(name)} ({definitions} PRIMARY KEY {', '.join(map(quote, key.split()))})")
        sql = f"INSERT INTO {quote(name)} ({', '.join(map(quote, names))}) VALUES ({', '.join(['?']*len(names))})"
        for row in rows:
            self.sql(sql, row)

    def summary(self, props):
        handle = UINT()
        check(get_summary(self.handle, None, len(props), c.byref(handle)), "Open Summary Information")
        try:
            for key, val in props.items():
                if isinstance(val, int):
                    check(set_summary(handle, key, 3, val, None, None), "Set numeric summary")
                else:
                    check(set_summary(handle, key, 30, 0, None, val), "Set text summary")
            check(persist_summary(handle), "Save Summary Information")
        finally:
            close(handle)

    def extract_cab(self, path):
        view, rec = UINT(), UINT()
        check(open_view(self.handle, "SELECT \x60Data\x60 FROM \x60_Streams\x60 WHERE \x60Name\x60 = 'Payload.cab'", c.byref(view)), "Open CAB stream")
        try:
            check(execute(view, 0), "Read CAB stream")
            check(fetch(view, c.byref(rec)), "Get CAB stream")
            buffer = c.create_string_buffer(1024*1024)
            with path.open("wb") as output:
                while True:
                    size = UINT(len(buffer))
                    check(read_stream(rec, 1, buffer, c.byref(size)), "Read embedded CAB")
                    if not size.value:
                        break
                    output.write(buffer.raw[:size.value])
        finally:
            close(rec)
            close(view)

def quote(name):
    return chr(96) + name + chr(96)

NAMESPACE = uuid.UUID("a2faebb8-d681-47a0-981c-f014ff0ada1c")
def identity(name):
    return "{" + str(uuid.uuid5(NAMESPACE, name)).upper() + "}"

ARCH = {"x86": ("Intel", 0, 0x014c), "x64": ("x64", 256, 0x8664), "ARM64": ("Arm64", 256, 0xaa64)}
VERSION = "0.1.0"
INSTALLER_REVISION = "release-0.1"
DISPLAY = "Version 0.1"
PAYLOAD = [
    ("FileApp", "QuietSwitch.exe", None),
    ("FileAbout", "About.txt", "About.txt"),
    ("FileGuide", "README.md", "README.md"),
    ("FileLicense", "LICENSE", "LICENSE"),
    ("FileDotnet", "Dotnet-License.txt", None),
    ("FileNotices", "Third-Party-Notices.txt", None),
]

def compatibility_guard(db):
    # AppSearch requires this table even when RegLocator only reads a raw value.
    db.table("Signature", ["Signature CHAR(72) NOT NULL", "FileName CHAR(255) NOT NULL",
        "MinVersion CHAR(20)", "MaxVersion CHAR(20)", "MinSize LONG", "MaxSize LONG",
        "MinDate LONG", "MaxDate LONG", "Languages CHAR(255)"], "Signature", [])
    db.table("AppSearch",["Property CHAR(72) NOT NULL","Signature_ CHAR(72) NOT NULL"],"Property Signature_",[
        ("OLDNSIS","OldSetupUninstall"),("QSOSBUILD","WindowsBuildNative"),("QSOSBUILD64","WindowsBuild64"),
        ("QSSTOREDIR","PreviousInstallDirectory"),("QSDEFAULTDESKTOP","PreviousDesktopShortcut"),
    ])
    current_version = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"
    db.table("RegLocator",["Signature_ CHAR(72) NOT NULL","Root SHORT NOT NULL","Key CHAR(255) NOT NULL","Name CHAR(255)","Type SHORT"],"Signature_",[
        ("OldSetupUninstall",1,r"Software\Microsoft\Windows\CurrentVersion\Uninstall\QuietSwitch","UninstallString",2),
        ("WindowsBuildNative",2,current_version,"CurrentBuildNumber",2),
        ("WindowsBuild64",2,current_version,"CurrentBuildNumber",18),
        ("PreviousInstallDirectory",1,r"Software\QuietSwitch\Installer","InstallLocation",2),
        ("PreviousDesktopShortcut",1,r"Software\QuietSwitch\Installer","DesktopShortcut",2),
    ])
    # The MSI service can report compatibility build 9600 on current Windows versions.
    db.table("LaunchCondition",["Condition CHAR(255) NOT NULL","Description CHAR(255) NOT NULL"],"Condition",[
        ("Installed OR QSOSBUILD64 >= 19041 OR QSOSBUILD >= 19041 OR WindowsBuild >= 19041",
            "Quiet Switch requires Windows 10 build 19041 or later."),
        ("REMOVE~=\"ALL\" OR NOT OLDNSIS",
            "Quiet Switch was installed using an older Setup.exe. Close Quiet Switch, uninstall that copy in Windows Settings > Apps, and reopen this MSI."),
    ])

def dialogs(db, artwork):
    db.table("Binary", ["Name CHAR(72) NOT NULL", "Data OBJECT NOT NULL"], "Name", [("Artwork", artwork)])
    db.table("TextStyle", ["TextStyle CHAR(72) NOT NULL","FaceName CHAR(32) NOT NULL","Size SHORT NOT NULL","Color LONG","StyleBits SHORT"],
        "TextStyle", [("Normal","Segoe UI",9,None,0),("Heading","Segoe UI",15,None,1)])
    db.table("Dialog", ["Dialog CHAR(72) NOT NULL","HCentering SHORT NOT NULL","VCentering SHORT NOT NULL","Width SHORT NOT NULL",
        "Height SHORT NOT NULL","Attributes LONG NOT NULL","Title CHAR(128)","Control_First CHAR(50)","Control_Default CHAR(50)","Control_Cancel CHAR(50)"],
        "Dialog", [
            ("Welcome",50,50,362,181,3,"Quiet Switch Setup","Desktop","Install","Cancel"),
            ("Maintenance",50,50,362,181,3,"Quiet Switch Setup","Repair","Close","Close"),
            ("Finished",50,50,362,181,3,"Quiet Switch Setup","Launch","Done","Done"),
        ])
    cols = ["Dialog_ CHAR(72) NOT NULL","Control CHAR(50) NOT NULL","Type CHAR(20) NOT NULL","X SHORT NOT NULL","Y SHORT NOT NULL",
        "Width SHORT NOT NULL","Height SHORT NOT NULL","Attributes LONG NOT NULL","Property CHAR(50)","Text CHAR(0)","Control_Next CHAR(50)","Help CHAR(50)"]
    controls = []
    def item(dialog, name, kind, x, y, width, height, value=None, prop=None, next_=None):
        controls.append((dialog,name,kind,x,y,width,height,3,prop,value,next_,None))
    for dialog in ("Welcome", "Maintenance", "Finished"):
        item(dialog,"Image","Bitmap",0,0,94,181,"Artwork")
        item(dialog,"Heading","Text",108,18,238,24,"{\\Heading}Quiet Switch")
    item("Welcome","Version","Text",108,46,239,20,f"{DISPLAY} · Built by Yamen Alshafai")
    item("Welcome","Note","Text",108,71,239,28,"Setup installs Quiet Switch for your Windows account and adds a Start menu shortcut.")
    item("Welcome","Desktop","CheckBox",108,109,208,15,"Create a desktop shortcut","QSDESKTOP","Install")
    item("Welcome","Install","PushButton",188,151,72,19,"&Install",next_="Cancel")
    item("Welcome","Cancel","PushButton",274,151,72,19,"Cancel",next_="Desktop")
    item("Maintenance","Note","Text",108,50,239,46,f"{DISPLAY} is already installed. Repair restores missing or damaged files. To uninstall, use Windows Settings > Apps.")
    item("Maintenance","Repair","PushButton",188,151,72,19,"&Repair",next_="Close")
    item("Maintenance","Close","PushButton",274,151,72,19,"&Close",next_="Repair")
    item("Finished","Note","Text",108,54,239,24,"Quiet Switch is ready. You can open it now or find it in Start.")
    item("Finished","Launch","CheckBox",108,86,232,15,"Open Quiet Switch","QSLAUNCH","About")
    item("Finished","About","CheckBox",108,111,232,15,"Read about Quiet Switch","QSABOUT","Done")
    item("Finished","Done","PushButton",274,151,72,19,"&Finish",next_="Launch")
    db.table("Control",cols,"Dialog_ Control",controls)
    db.table("CheckBox",["Property CHAR(72) NOT NULL","Value CHAR(64)"],"Property",[(prop,"1") for prop in ("QSDESKTOP","QSLAUNCH","QSABOUT")])
    db.table("ControlEvent",["Dialog_ CHAR(72) NOT NULL","Control_ CHAR(50) NOT NULL","Event CHAR(50) NOT NULL","Argument CHAR(255) NOT NULL",
        "Condition CHAR(255)","Ordering SHORT"],"Dialog_ Control_ Event Argument",[
            ("Welcome","Install","EndDialog","Return","1",1),("Welcome","Cancel","EndDialog","Exit","1",1),
            ("Maintenance","Repair","[REINSTALL]","ALL","1",1),
            ("Maintenance","Repair","[REINSTALLMODE]","amus","1",2),
            ("Maintenance","Repair","EndDialog","Return","1",3),
            ("Maintenance","Close","[QSCLOSE]","1","1",1),
            ("Maintenance","Close","EndDialog","Return","1",2),
            ("Finished","Done","DoAction","OpenQuietSwitch","QSLAUNCH = 1",1),
            ("Finished","Done","DoAction","OpenAbout","QSABOUT = 1",2),
            ("Finished","Done","EndDialog","Return","1",3),
        ])

def build(architecture, executable, source, notices, output, staging):
    platform, attributes, machine = ARCH[architecture]
    with executable.open("rb") as handle:
        handle.seek(0x3c)
        handle.seek(struct.unpack("<I",handle.read(4))[0])
        assert handle.read(4) == b"PE\0\0" and struct.unpack("<H",handle.read(2))[0] == machine

    provided = {"FileApp": executable, "FileDotnet": notices / "LICENSE.txt", "FileNotices": notices / "ThirdPartyNotices.txt"}
    paths = [(key, filename, source / relative if relative else provided[key]) for key, filename, relative in PAYLOAD]
    ddf = staging / "setup.ddf"
    ddf.write_text("\n".join([
        ".OPTION EXPLICIT", ".Set Cabinet=ON", ".Set Compress=ON", ".Set CompressionType=LZX",
        ".Set CompressionMemory=21", ".Set DiskDirectoryTemplate=.", ".Set CabinetNameTemplate=Payload.cab",
        ".Set MaxDiskSize=0",
        *[f'"{path}" {key}' for key,_,path in paths],
    ]), encoding="ascii")
    result = subprocess.run(["makecab.exe", "/V1", "/F", str(ddf)], cwd=staging, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    cab = staging / "Payload.cab"
    upgrade = identity("QuietSwitch family")
    with Database(output, 3) as db:
        props = {
            "ProductName":"Quiet Switch", "ProductVersion":VERSION, "ProductLanguage":"1033",
            "Manufacturer":"Yamen Alshafai",
            "ProductCode":identity(f"Quiet Switch {architecture} {VERSION} {INSTALLER_REVISION}"), "UpgradeCode":upgrade,
            "INSTALLLEVEL":"1", "ARPNOMODIFY":"1",
            "SecureCustomProperties":"QSDESKTOP;OLDNSIS;RELATEDQUIETSWITCH;QSOSBUILD;QSOSBUILD64;QSSTOREDIR;QSDEFAULTDESKTOP;INSTALLDIR",
            "DefaultUIFont":"Normal", "QSLAUNCH":"1", "REBOOT":"ReallySuppress",
        }
        db.table("Property", ["Property CHAR(72) NOT NULL","Value CHAR(0) NOT NULL"], "Property", [(k,v) for k,v in props.items() if v])
        db.table("Directory",["Directory CHAR(72) NOT NULL","Directory_Parent CHAR(72)","DefaultDir CHAR(255) NOT NULL"],"Directory",[
            ("TARGETDIR",None,"SourceDir"),("LocalAppDataFolder","TARGETDIR","."),("UserPrograms","LocalAppDataFolder","Programs"),
            ("INSTALLDIR","UserPrograms","QUIETS~1|Quiet Switch"),("ProgramMenuFolder","TARGETDIR","."),("DesktopFolder","TARGETDIR","."),
        ])
        db.table("Feature",["Feature CHAR(38) NOT NULL","Feature_Parent CHAR(38)","Title CHAR(64)","Description CHAR(255)",
            "Display SHORT","Level SHORT NOT NULL","Directory_ CHAR(72)","Attributes SHORT NOT NULL"],"Feature",[
            ("Main",None,"Quiet Switch",None,1,1,"INSTALLDIR",16),("Desktop","Main","Desktop shortcut",None,2,2,None,8),
        ])
        db.table("Condition",["Feature_ CHAR(38) NOT NULL","Level SHORT NOT NULL","Condition CHAR(255)"],"Feature_ Level",[("Desktop",1,"QSDESKTOP = 1")])
        components = [("App","INSTALLDIR","AppMarker"),("StartMenu","ProgramMenuFolder","StartMarker"),("DesktopLink","DesktopFolder","DesktopMarker")]
        db.table("Component",["Component CHAR(72) NOT NULL","ComponentId CHAR(38)","Directory_ CHAR(72) NOT NULL","Attributes SHORT NOT NULL",
            "Condition CHAR(255)","KeyPath CHAR(72)"],"Component",[
                (key,identity(architecture+" "+key),directory,attributes|4,None,marker) for key,directory,marker in components
            ])
        db.table("FeatureComponents",["Feature_ CHAR(38) NOT NULL","Component_ CHAR(72) NOT NULL"],"Feature_ Component_",[
            ("Main","App"),("Main","StartMenu"),("Desktop","DesktopLink"),
        ])
        db.table("Registry",["Registry CHAR(72) NOT NULL","Root SHORT NOT NULL","Key CHAR(255) NOT NULL","Name CHAR(255)","Value CHAR(0)",
            "Component_ CHAR(72) NOT NULL"],"Registry",[
            ("AppMarker",1,r"Software\QuietSwitch\Installer","InstallLocation","[INSTALLDIR]","App"),
            ("CompatMarker",1,r"Software\Microsoft\Windows\CurrentVersion\Uninstall\QuietSwitch","InstallLocation","[INSTALLDIR]","App"),
            ("StartMarker",1,r"Software\QuietSwitch\Installer","StartMenu","1","StartMenu"),
            ("DesktopMarker",1,r"Software\QuietSwitch\Installer","DesktopShortcut","1","DesktopLink"),
        ])
        db.table("File",["File CHAR(72) NOT NULL","Component_ CHAR(72) NOT NULL","FileName CHAR(255) NOT NULL","FileSize LONG NOT NULL",
            "Version CHAR(72)","Language CHAR(20)","Attributes SHORT","Sequence SHORT NOT NULL"],"File",[
            (key,"App",name,path.stat().st_size,"0.1.0.0" if key=="FileApp" else None,None,16384,index)
            for index,(key,name,path) in enumerate(paths,1)
        ])
        db.table("Media",["DiskId SHORT NOT NULL","LastSequence SHORT NOT NULL","DiskPrompt CHAR(64)","Cabinet CHAR(255)",
            "VolumeLabel CHAR(32)","Source CHAR(72)"],"DiskId",[(1,len(paths),None,"#Payload.cab",None,None)])
        db.sql("INSERT INTO \x60_Streams\x60 (\x60Name\x60,\x60Data\x60) VALUES (?,?)",("Payload.cab",cab))
        db.table("Shortcut",["Shortcut CHAR(72) NOT NULL","Directory_ CHAR(72) NOT NULL","Name CHAR(128) NOT NULL",
            "Component_ CHAR(72) NOT NULL","Target CHAR(72) NOT NULL","Arguments CHAR(255)","Description CHAR(255)",
            "Hotkey SHORT","Icon_ CHAR(72)","IconIndex SHORT","ShowCmd SHORT","WkDir CHAR(72)"],"Shortcut",[
            (f"{key}Shortcut",directory,"QUIETS~1|Quiet Switch",key,"[#FileApp]","--show","Open Quiet Switch",None,None,None,1,"INSTALLDIR")
            for key,directory,_ in components[1:]
        ])
        compatibility_guard(db)
        db.table("Upgrade",["UpgradeCode CHAR(38) NOT NULL","VersionMin CHAR(20)","VersionMax CHAR(20)","Language CHAR(20)",
            "Attributes LONG NOT NULL","Remove CHAR(255)","ActionProperty CHAR(72) NOT NULL"],"UpgradeCode VersionMin VersionMax Language Attributes",[
            (upgrade,None,VERSION,None,512,None,"RELATEDQUIETSWITCH"),
        ])
        db.table("CustomAction",["Action CHAR(72) NOT NULL","Type SHORT NOT NULL","Source CHAR(72)","Target CHAR(255)","ExtendedType LONG"],"Action",[
            ("SetArpPath",51,"ARPINSTALLLOCATION","[INSTALLDIR]",None),
            ("UsePreviousInstallDirectory",51,"INSTALLDIR","[QSSTOREDIR]",None),
            ("KeepDesktopShortcut",51,"QSDESKTOP","1",None),
            ("OpenQuietSwitch",210,"FileApp","--show",None),
            ("OpenAbout",226,"INSTALLDIR",'"[WindowsFolder]notepad.exe" "[#FileAbout]"',None),
        ])
        seq = ["Action CHAR(72) NOT NULL","Condition CHAR(255)","Sequence SHORT"]
        pre = [("FindRelatedProducts",None,25),("AppSearch",None,50),("LaunchConditions",None,100),
               ("UsePreviousInstallDirectory","QSSTOREDIR AND (Installed OR (RELATEDQUIETSWITCH AND NOT INSTALLDIR))",550)]
        desktop_default = "RELATEDQUIETSWITCH AND QSDEFAULTDESKTOP = 1 AND NOT QSDESKTOP"
        costing = [("CostInitialize",None,800),("FileCost",None,900),("CostFinalize",None,1000)]
        base = costing + [("InstallValidate",None,1400),("InstallInitialize",None,1500)]
        db.table("InstallExecuteSequence",seq,"Action",pre+base+[
            ("KeepDesktopShortcut",f"UILevel < 5 AND ({desktop_default})",600),
            ("RemoveExistingProducts","RELATEDQUIETSWITCH AND NOT Installed",1550),
            ("ProcessComponents",None,1600),("UnpublishFeatures",None,1800),("RemoveRegistryValues",None,2600),
            ("RemoveShortcuts",None,3200),("RemoveFiles",None,3500),("RemoveFolders",None,3600),
            ("InstallFiles",None,4000),("CreateShortcuts",None,4500),
            ("WriteRegistryValues",None,5000),("SetArpPath",None,5990),("RegisterUser",None,6000),("RegisterProduct",None,6100),
            ("PublishFeatures",None,6300),("PublishProduct",None,6400),("InstallFinalize",None,6600),
        ])
        db.table("InstallUISequence",seq,"Action",pre+[
            ("KeepDesktopShortcut",desktop_default,600),("Welcome","NOT Installed",650),
            ("Maintenance","Installed AND NOT (REMOVE OR REINSTALL OR RESUME)",660),
        ]+costing+[("ExecuteAction","NOT QSCLOSE",1300),("Finished","NOT QSCLOSE AND NOT REMOVE AND (NOT Installed OR REINSTALL)",-1)])
        db.table("AdminExecuteSequence",seq,"Action",base+[("InstallAdminPackage",None,3900),("InstallFiles",None,4000),("InstallFinalize",None,6600)])
        dialogs(db,source / "installer" / "Setup-Wizard.bmp")
        app_digest = digest(executable)
        schema_digest = digest(Path(__file__))
        db.summary({2:"Quiet Switch Setup",3:f"{DISPLAY} ({architecture})",4:"Yamen Alshafai",
            7:platform+";1033",9:identity("Quiet Switch "+architecture+" "+app_digest+" "+schema_digest),14:500,15:10,18:"Quiet Switch installer builder",19:2})
        check(commit(db.handle), "Commit MSI")
    check(verify_package(str(output)), "Verify Windows Installer package")
    with Database(output,0) as db:
        saved = staging / "extracted.cab"
        db.extract_cab(saved)
    if digest(cab) != digest(saved):
        raise RuntimeError("Stored cabinet differs from the original")
    expanded = staging / "expanded"
    expanded.mkdir()
    subprocess.run(["expand.exe","-F:*",str(saved),str(expanded)],check=True,capture_output=True)
    for name,_,original in paths:
        if digest(expanded / name) != digest(original):
            raise RuntimeError(f"MSI payload did not match {name}")
    print(f"{architecture}: MSI validated and all {len(paths)} payload files matched.",flush=True)

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream,"sha256").hexdigest()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=ARCH, required=True)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--notices", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--work", type=Path, required=True)
    args = parser.parse_args()
    source = Path(__file__).resolve().parent.parent
    folder = args.work.resolve()
    folder.mkdir(parents=True,exist_ok=True)
    output = args.output.resolve()
    with tempfile.TemporaryDirectory(prefix="msi-",dir=folder) as staging:
        build(args.arch,args.exe.resolve(),source,args.notices.resolve(),output,Path(staging))

if __name__ == "__main__":
    main()

