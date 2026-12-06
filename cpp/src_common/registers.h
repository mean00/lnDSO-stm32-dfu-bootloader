#pragma once

#define APP_ADDRESS (FLASH_BASE_ADDR + (FLASH_BOOTLDR_SIZE_KB) * 1024)

#define RCC_CSR (*(volatile uint32_t *)0x40021024U)
#define RCC_CSR_LPWRRSTF (1 << 31)
#define RCC_CSR_WWDGRSTF (1 << 30)
#define RCC_CSR_IWDGRSTF (1 << 29)
#define RCC_CSR_SFTRSTF (1 << 28)
#define RCC_CSR_PORRSTF (1 << 27)
#define RCC_CSR_PINRSTF (1 << 26)
#define RCC_CSR_RMVF (1 << 24)

#define configTICK_RATE_HZ 1000
#ifdef USE_GD32_CRYSTALLESS
/* HSI/2 × 9 = 36 MHz */
#define configSYSTICK_CLOCK_HZ (36 * 1000 * 1000)
#else
/* HSE 8 MHz × 9 = 72 MHz */
#define configSYSTICK_CLOCK_HZ (72 * 1000 * 1000)
#endif

#define portNVIC_SYSTICK_CTRL_REG (*((volatile uint32_t *)0xe000e010))
#define portNVIC_SYSTICK_LOAD_REG (*((volatile uint32_t *)0xe000e014))
#define portNVIC_SYSTICK_CURRENT_VALUE_REG (*((volatile uint32_t *)0xe000e018))
#define portNVIC_SHPR3_REG (*((volatile uint32_t *)0xe000ed20))
#define portNVIC_SYSTICK_CLK_BIT (1UL << 2UL)
#define portNVIC_SYSTICK_INT_BIT (1UL << 1UL)
#define portNVIC_SYSTICK_ENABLE_BIT (1UL << 0UL)

/* --- STM32F103 / GD32F103 GPIO registers -------------------------------- */
#define GPIOA 0x40010800UL
#define GPIOB 0x40010C00UL
#define GPIOC 0x40011000UL
#define GPIOD 0x40011400UL
#define GPIOE 0x40011800UL

#define GPIO_CRL(port) (*(volatile uint32_t *)((port) + 0x00UL))
#define GPIO_CRH(port) (*(volatile uint32_t *)((port) + 0x04UL))
#define GPIO_IDR(port) (*(volatile uint32_t *)((port) + 0x08UL))
#define GPIO_ODR(port) (*(volatile uint32_t *)((port) + 0x0CUL))
#define GPIO_BSRR(port) (*(volatile uint32_t *)((port) + 0x10UL))
#define GPIO_BRR(port) (*(volatile uint32_t *)((port) + 0x14UL))
#define GPIO_LCKR(port) (*(volatile uint32_t *)((port) + 0x18UL))

#define GPIO0 (1U << 0)
#define GPIO1 (1U << 1)
#define GPIO2 (1U << 2)
#define GPIO3 (1U << 3)
#define GPIO4 (1U << 4)
#define GPIO5 (1U << 5)
#define GPIO6 (1U << 6)
#define GPIO7 (1U << 7)
#define GPIO8 (1U << 8)
#define GPIO9 (1U << 9)
#define GPIO10 (1U << 10)
#define GPIO11 (1U << 11)
#define GPIO12 (1U << 12)
#define GPIO13 (1U << 13)
#define GPIO14 (1U << 14)
#define GPIO15 (1U << 15)
