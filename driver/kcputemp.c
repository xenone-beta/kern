/*
 * KCPUTemp: minimal read-only CPU temperature driver for Kern.
 *
 * Deliberately narrow: no generic MSR / port / PCI access is exposed. One IOCTL returns one number
 * (millidegrees C, or -1). Only SYSTEM and Administrators can open the device.
 *   Intel: IA32_PACKAGE_THERM_STATUS (0x1B1) with TjMax from MSR_TEMPERATURE_TARGET (0x1A2)
 *   AMD Zen: THM_TCON_CUR_TMP (SMN 0x59800) through the root complex index/data pair
 *
 * UNTESTED on real hardware. Needs a signature the OS accepts (test signing on, or an attestation-signed build).
 */
#include <ntddk.h>
#include <wdmsec.h>
#include <intrin.h>

#define IOCTL_KCPU_TEMP CTL_CODE(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, FILE_READ_ACCESS)

static UNICODE_STRING gDev, gLink;
static FAST_MUTEX gLock;

static BOOLEAN Vendor(const char *want)
{
    int r[4];
    char v[13];
    __cpuid(r, 0);
    RtlCopyMemory(v + 0, &r[1], 4);
    RtlCopyMemory(v + 4, &r[3], 4);
    RtlCopyMemory(v + 8, &r[2], 4);
    v[12] = 0;
    return RtlCompareMemory(v, want, 12) == 12;
}

static LONG ReadIntel(void)
{
    int r[4];
    LONG result = -1;
    KAFFINITY old;

    __cpuid(r, 6);
    if (!(r[0] & (1 << 0)) || !(r[0] & (1 << 6))) return -1; /* needs DTS and package thermal */

    old = KeSetSystemAffinityThreadEx(1);
    __try {
        ULONG64 target = __readmsr(0x1A2);
        ULONG64 status = __readmsr(0x1B1);
        ULONG tj = (ULONG)((target >> 16) & 0xFF);
        if (tj == 0) tj = 100;
        if (status & (1ULL << 31)) {
            ULONG readout = (ULONG)((status >> 16) & 0x7F);
            if (readout <= tj) result = (LONG)((tj - readout) * 1000);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        result = -1;
    }
    KeRevertToUserAffinityThreadEx(old);
    return result;
}

static LONG ReadAmd(void)
{
    int r[4];
    ULONG family, vid = 0, addr = 0x00059800, val = 0, raw;
    PCI_SLOT_NUMBER slot;
    LONG milli;

    __cpuid(r, 1);
    family = ((ULONG)r[0] >> 8) & 0xF;
    if (family == 0xF) family += ((ULONG)r[0] >> 20) & 0xFF;
    if (family < 0x17) return -1; /* Zen and newer only */

    slot.u.AsULONG = 0; /* bus 0, device 0, function 0: the root complex */
    ExAcquireFastMutex(&gLock);
    if (HalGetBusDataByOffset(PCIConfiguration, 0, slot.u.AsULONG, &vid, 0, 4) != 4 || (vid & 0xFFFF) != 0x1022) {
        ExReleaseFastMutex(&gLock);
        return -1;
    }
    HalSetBusDataByOffset(PCIConfiguration, 0, slot.u.AsULONG, &addr, 0xB8, 4);
    HalGetBusDataByOffset(PCIConfiguration, 0, slot.u.AsULONG, &val, 0xBC, 4);
    ExReleaseFastMutex(&gLock);

    raw = (val >> 21) & 0x7FF;
    milli = (LONG)(raw * 125);
    if (val & 0x80000) milli -= 49000; /* temperature range select */
    return (milli > 0 && milli < 125000) ? milli : -1;
}

static NTSTATUS Complete(PIRP irp, NTSTATUS st, ULONG_PTR info)
{
    irp->IoStatus.Status = st;
    irp->IoStatus.Information = info;
    IoCompleteRequest(irp, IO_NO_INCREMENT);
    return st;
}

static NTSTATUS DispatchCreateClose(PDEVICE_OBJECT dev, PIRP irp)
{
    UNREFERENCED_PARAMETER(dev);
    return Complete(irp, STATUS_SUCCESS, 0);
}

static NTSTATUS DispatchControl(PDEVICE_OBJECT dev, PIRP irp)
{
    PIO_STACK_LOCATION sp = IoGetCurrentIrpStackLocation(irp);
    UNREFERENCED_PARAMETER(dev);

    if (sp->Parameters.DeviceIoControl.IoControlCode != IOCTL_KCPU_TEMP) return Complete(irp, STATUS_INVALID_DEVICE_REQUEST, 0);
    if (sp->Parameters.DeviceIoControl.OutputBufferLength < sizeof(LONG)) return Complete(irp, STATUS_BUFFER_TOO_SMALL, 0);

    {
        LONG t = Vendor("GenuineIntel") ? ReadIntel() : Vendor("AuthenticAMD") ? ReadAmd() : -1;
        *(LONG *)irp->AssociatedIrp.SystemBuffer = t;
    }
    return Complete(irp, STATUS_SUCCESS, sizeof(LONG));
}

static VOID Unload(PDRIVER_OBJECT drv)
{
    IoDeleteSymbolicLink(&gLink);
    IoDeleteDevice(drv->DeviceObject);
}

NTSTATUS DriverEntry(PDRIVER_OBJECT drv, PUNICODE_STRING reg)
{
    PDEVICE_OBJECT dev;
    NTSTATUS st;
    UNREFERENCED_PARAMETER(reg);

    RtlInitUnicodeString(&gDev, L"\\Device\\KCPUTemp");
    RtlInitUnicodeString(&gLink, L"\\DosDevices\\KCPUTemp");
    ExInitializeFastMutex(&gLock);

    st = IoCreateDeviceSecure(drv, 0, &gDev, FILE_DEVICE_UNKNOWN, FILE_DEVICE_SECURE_OPEN, FALSE,
                              &SDDL_DEVOBJ_SYS_ALL_ADM_ALL, NULL, &dev);
    if (!NT_SUCCESS(st)) return st;
    st = IoCreateSymbolicLink(&gLink, &gDev);
    if (!NT_SUCCESS(st)) { IoDeleteDevice(dev); return st; }

    drv->MajorFunction[IRP_MJ_CREATE] = DispatchCreateClose;
    drv->MajorFunction[IRP_MJ_CLOSE] = DispatchCreateClose;
    drv->MajorFunction[IRP_MJ_DEVICE_CONTROL] = DispatchControl;
    drv->DriverUnload = Unload;
    dev->Flags &= ~DO_DEVICE_INITIALIZING;
    return STATUS_SUCCESS;
}
