// SPDX-License-Identifier: Apache-2.0
package io.github.ericcurtin.paceborne

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.content.Context
import android.os.Build
import android.os.Handler
import java.util.UUID

/** Bluetooth sensors with the standard services. The bytes go to Rust as they come. */
@SuppressLint("MissingPermission")
class Sensors(private val context: Context, private val handler: Handler, private val out: Out) {
    interface Out {
        /** 0 searching, 1 connected, 2 gone. */
        fun state(address: String, name: String, state: Int)
        fun value(address: String, number: Int, bytes: ByteArray)
    }

    private val all = mutableListOf<Sensor>()

    fun connect(address: String, name: String) {
        val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter ?: return
        val device = try {
            adapter.getRemoteDevice(address)
        } catch (_: IllegalArgumentException) {
            return
        }
        all += Sensor(device, name).also { it.open(false) }
    }

    fun write(address: String, number: Int, bytes: ByteArray) =
        all.filter { it.address == address }.forEach { it.write(number, bytes) }

    fun close() {
        all.forEach { it.close() }
        all.clear()
    }

    private inner class Sensor(private val device: BluetoothDevice, private val name: String) : BluetoothGattCallback() {
        private var gatt: BluetoothGatt? = null
        private var closed = false
        private val waiting = ArrayDeque<(BluetoothGatt) -> Unit>()
        private var busy = false
        private var asked = false
        val address: String get() = device.address

        fun open(patient: Boolean) {
            if (closed) return
            out.state(device.address, name, 0)
            gatt?.close()
            // A patient connection costs little and waits until the sensor is there again.
            gatt = try {
                device.connectGatt(context, patient, this, BluetoothDevice.TRANSPORT_LE)
            } catch (_: SecurityException) {
                null
            }
        }

        fun close() {
            closed = true
            try {
                gatt?.disconnect()
                gatt?.close()
            } catch (_: SecurityException) {
                // The permission was taken away during the run.
            }
        }

        override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
            when (newState) {
                BluetoothProfile.STATE_CONNECTED -> gatt.discoverServices()
                BluetoothProfile.STATE_DISCONNECTED -> {
                    out.state(device.address, name, 2)
                    handler.postDelayed({ open(true) }, 1500)
                }
            }
        }

        override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
            out.state(device.address, name, 1)
            synchronized(waiting) { waiting.clear() }
            // What our app on a watch shows is longer than the smallest packet.
            if (gatt.services.any { number(it.uuid) == WRIST }) waiting += {
                asked = true
                if (!it.requestMtu(200)) onMtuChanged(it, 0, 0)
            }
            for (service in gatt.services) {
                for (characteristic in service.characteristics) {
                    val number = number(characteristic.uuid)
                    if (number in MEASURES) waiting += { listen(it, characteristic) }
                    if (number in VALUES) waiting += { it.readCharacteristic(characteristic) }
                }
            }
            for (service in gatt.services) {
                for (characteristic in service.characteristics) {
                    OPENINGS[number(characteristic.uuid)]?.let { bytes -> waiting += { write(it, characteristic, bytes) } }
                }
            }
            next(gatt)
        }

        // Bluetooth takes one request at a time.
        private fun next(gatt: BluetoothGatt) {
            val job = synchronized(waiting) { waiting.removeFirstOrNull().also { busy = it != null } }
            job?.invoke(gatt)
        }

        fun write(number: Int, bytes: ByteArray) {
            val gatt = gatt ?: return
            val characteristic = gatt.services.flatMap { it.characteristics }.find { number(it.uuid) == number } ?: return
            val idle = synchronized(waiting) {
                waiting += { write(it, characteristic, bytes) }
                !busy
            }
            if (idle) next(gatt)
        }

        private fun listen(gatt: BluetoothGatt, characteristic: BluetoothGattCharacteristic) {
            gatt.setCharacteristicNotification(characteristic, true)
            val switch = characteristic.getDescriptor(uuid(0x2902)) ?: return next(gatt)
            val indicate = characteristic.properties and BluetoothGattCharacteristic.PROPERTY_NOTIFY == 0
            val on = if (indicate) BluetoothGattDescriptor.ENABLE_INDICATION_VALUE
            else BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
            if (Build.VERSION.SDK_INT >= 33) {
                gatt.writeDescriptor(switch, on)
            } else {
                @Suppress("DEPRECATION")
                switch.value = on
                @Suppress("DEPRECATION")
                gatt.writeDescriptor(switch)
            }
        }

        private fun write(gatt: BluetoothGatt, characteristic: BluetoothGattCharacteristic, bytes: ByteArray) {
            if (Build.VERSION.SDK_INT >= 33) {
                gatt.writeCharacteristic(characteristic, bytes, BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT)
            } else {
                @Suppress("DEPRECATION")
                characteristic.value = bytes
                @Suppress("DEPRECATION")
                gatt.writeCharacteristic(characteristic)
            }
        }

        override fun onMtuChanged(gatt: BluetoothGatt, mtu: Int, status: Int) {
            // The other side can change it without being asked.
            if (asked) {
                asked = false
                next(gatt)
            }
        }

        override fun onCharacteristicWrite(gatt: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) = next(gatt)

        override fun onDescriptorWrite(gatt: BluetoothGatt, descriptor: BluetoothGattDescriptor, status: Int) {
            // A sensor that wants to be paired first says so here. Android asks the user and tries again.
            if (status == BluetoothGatt.GATT_INSUFFICIENT_AUTHENTICATION || status == BluetoothGatt.GATT_INSUFFICIENT_ENCRYPTION) {
                device.createBond()
                handler.postDelayed({ gatt.discoverServices() }, 8000)
            } else {
                next(gatt)
            }
        }

        override fun onCharacteristicChanged(gatt: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray) {
            out.value(device.address, number(c.uuid), value)
        }

        @Deprecated("For Android 12 and older")
        override fun onCharacteristicChanged(gatt: BluetoothGatt, c: BluetoothGattCharacteristic) {
            @Suppress("DEPRECATION")
            if (Build.VERSION.SDK_INT < 33) out.value(device.address, number(c.uuid), c.value ?: return)
        }

        override fun onCharacteristicRead(gatt: BluetoothGatt, c: BluetoothGattCharacteristic, value: ByteArray, status: Int) {
            if (status == BluetoothGatt.GATT_SUCCESS) out.value(device.address, number(c.uuid), value)
            next(gatt)
        }

        @Deprecated("For Android 12 and older")
        override fun onCharacteristicRead(gatt: BluetoothGatt, c: BluetoothGattCharacteristic, status: Int) {
            if (Build.VERSION.SDK_INT >= 33) return
            @Suppress("DEPRECATION")
            if (status == BluetoothGatt.GATT_SUCCESS) c.value?.let { out.value(device.address, number(c.uuid), it) }
            next(gatt)
        }
    }

    companion object {
        /** Heart rate, running speed, cycling speed, cycling power, fitness machine; then weight, body, pressure, glucose, oxygen, temperature. */
        val SERVICES = listOf(
            0x180D, 0x1814, 0x1816, 0x1818, 0x1826,
            0x181D, 0x181B, 0x1810, 0x1808, 0x1822, 0x1809,
        )

        /** What is sent again and again. */
        private val MEASURES = setOf(
            0x2A37, 0x2A53, 0x2A5B, 0x2A63, 0x2ACD, 0x2AD2, 0x2AD1, 0x2AD9, 0x2A19,
            0x2A9D, 0x2A9C, 0x2A35, 0x2A18, 0x2A52, 0x2A5E, 0x2A5F, 0x2A1C, 0xFA52,
        )

        /** The service of our app on a watch. */
        private const val WRIST = 0xFA50

        /** What is read once. */
        private val VALUES = setOf(0x2A19)

        /** Written at the end: a glucose meter sends its records only when asked, a trainer is steered only when asked. */
        private val OPENINGS = mapOf(0x2A52 to byteArrayOf(1, 1), 0x2AD9 to byteArrayOf(0))

        fun uuid(number: Int): UUID = UUID.fromString(String.format("%08x-0000-1000-8000-00805f9b34fb", number))

        fun number(uuid: UUID): Int = (uuid.mostSignificantBits ushr 32).toInt()
    }
}
